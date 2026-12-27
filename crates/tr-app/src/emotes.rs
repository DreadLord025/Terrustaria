//! The emote bubbles — `EmoteBubble` (`GameContent/UI/EmoteBubble.cs`):
//! the by-ID map, the 8×N `Extra_48` sheet (row 0 = the pop shell, each
//! emote rides 2 animation frames in `emote*2%8 + frame` columns of row
//! `1 + emote/4`), the 360-tick lifetime with the 6-tick pop gates and the
//! `UIEmotesMenu` wheel (the 8-column grid of the `EmoteButton` sprites).
//!
//! The port anchors the bubbles to the local player only (the NPC reactions
//! need the town NPCs — `CheckForNPCsToReactToEmoteBubble` `ai[0] = 19`
//! stays out with M4-TOWN); the emote NAMES are the `EmoteID` const names
//! looked up through the localized `EmojiName.<const>` rows (`resolve`).

/// `EmoteID.Count` (`EmoteID.cs:9`).
pub const EMOTE_COUNT: i32 = 151;
/// `EMOTE_SHEET_VERTICAL_FRAMES` (`EmoteBubble.cs:39`).
pub const SHEET_ROWS: i32 = 2 + (EMOTE_COUNT - 1) / 4;

/// The `EmoteID` const names by id (`EmoteID.Search.GetName`); `resolve`
/// keys the `/emoji` name form off the localized `EmojiName.<const>` rows.
pub const EMOTE_NAMES: [(i32, &str); 151] = [
(0, "EmotionLove"),
    (1, "EmotionAnger"),
    (2, "EmotionCry"),
    (3, "EmotionAlert"),
    (4, "WeatherRain"),
    (5, "WeatherLightning"),
    (6, "WeatherRainbow"),
    (7, "ItemRing"),
    (8, "DebuffPoison"),
    (9, "DebuffBurn"),
    (10, "DebuffSilence"),
    (11, "DebuffCurse"),
    (12, "CritterBee"),
    (13, "CritterSlime"),
    (14, "MiscTree"),
    (15, "EmoteLaugh"),
    (16, "EmoteFear"),
    (17, "EmoteNote"),
    (18, "EventBloodmoon"),
    (19, "EventEclipse"),
    (20, "EventPumpkin"),
    (21, "EventSnow"),
    (22, "BiomeSky"),
    (23, "BiomeOtherworld"),
    (24, "BiomeJungle"),
    (25, "BiomeCrimson"),
    (26, "BiomeCorruption"),
    (27, "BiomeHallow"),
    (28, "BiomeDesert"),
    (29, "BiomeBeach"),
    (30, "BiomeRocklayer"),
    (31, "BiomeLavalayer"),
    (32, "BiomeSnow"),
    (33, "RPSWinScissors"),
    (34, "RPSWinRock"),
    (35, "RPSWinPaper"),
    (36, "RPSScissors"),
    (37, "RPSRock"),
    (38, "RPSPaper"),
    (39, "BossEoC"),
    (40, "BossEoW"),
    (41, "BossBoC"),
    (42, "BossQueenBee"),
    (43, "BossSkeletron"),
    (44, "BossWoF"),
    (45, "BossDestroyer"),
    (46, "BossSkeletronPrime"),
    (47, "BossTwins"),
    (48, "BossPlantera"),
    (49, "BossGolem"),
    (50, "BossFishron"),
    (51, "BossKingSlime"),
    (52, "BossCultist"),
    (53, "BossMoonmoon"),
    (54, "BossMourningWood"),
    (55, "BossPumpking"),
    (56, "BossEverscream"),
    (57, "BossIceQueen"),
    (58, "BossSantank"),
    (59, "BossPirateship"),
    (60, "BossMartianship"),
    (61, "CritterZombie"),
    (62, "CritterBunny"),
    (63, "CritterButterfly"),
    (64, "CritterGoblin"),
    (65, "CritterPirate"),
    (66, "CritterSnowman"),
    (67, "CritterSpider"),
    (68, "CritterBird"),
    (69, "CritterMouse"),
    (70, "CritterGoldfish"),
    (71, "CritterMartian"),
    (72, "CritterSkeleton"),
    (73, "ItemLifePotion"),
    (74, "ItemManaPotion"),
    (75, "ItemSoup"),
    (76, "ItemCookedFish"),
    (77, "ItemAle"),
    (78, "ItemSword"),
    (79, "ItemFishingRod"),
    (80, "ItemBugNet"),
    (81, "ItemDynamite"),
    (82, "ItemMinishark"),
    (83, "ItemCog"),
    (84, "ItemTombstone"),
    (85, "ItemGoldpile"),
    (86, "ItemDiamondRing"),
    (87, "EmoteConfused"),
    (88, "EmoteKiss"),
    (89, "EmoteSleep"),
    (90, "ItemPickaxe"),
    (91, "EmoteRun"),
    (92, "EmoteKick"),
    (93, "EmoteFight"),
    (94, "EmoteEating"),
    (95, "WeatherSunny"),
    (96, "WeatherCloudy"),
    (97, "WeatherStorming"),
    (98, "WeatherSnowstorm"),
    (99, "EventMeteor"),
    (100, "MiscFire"),
    (101, "TownMerchant"),
    (102, "TownNurse"),
    (103, "TownArmsDealer"),
    (104, "TownDryad"),
    (105, "TownGuide"),
    (106, "TownOldman"),
    (107, "TownDemolitionist"),
    (108, "TownClothier"),
    (109, "TownGoblinTinkerer"),
    (110, "TownWizard"),
    (111, "TownMechanic"),
    (112, "TownSanta"),
    (113, "TownTruffle"),
    (114, "TownSteampunker"),
    (115, "TownDyeTrader"),
    (116, "TownPartyGirl"),
    (117, "TownCyborg"),
    (118, "TownPainter"),
    (119, "TownWitchDoctor"),
    (120, "TownPirate"),
    (121, "TownStylist"),
    (122, "TownTravellingMerchant"),
    (123, "TownAngler"),
    (124, "TownSkeletonMerchant"),
    (125, "TownTaxCollector"),
    (126, "PartyPresent"),
    (127, "PartyBalloons"),
    (128, "PartyCake"),
    (129, "PartyHats"),
    (130, "TownBartender"),
    (131, "ItemBeer"),
    (132, "ItemDefenderMedal"),
    (133, "EventOldOnesArmy"),
    (134, "EmoteSadness"),
    (135, "EmoteAnger"),
    (136, "EmoteHappiness"),
    (137, "EmoteWink"),
    (138, "EmoteScowl"),
    (139, "EmoteSilly"),
    (140, "TownGolfer"),
    (141, "TownBestiaryGirl"),
    (142, "TownBestiaryGirlFox"),
    (143, "BossEmpressOfLight"),
    (144, "BossQueenSlime"),
    (145, "TownPrincess"),
    (146, "Peckish"),
    (147, "Hungry"),
    (148, "Starving"),
    (149, "LucyTheAxe"),
    (150, "BossDeerclops"),
];

/// One `EmotesGroupListItem`'s roster (`UIEmotesMenu.TryAddingList`,
/// `UIEmotesMenu.cs:100-106`): the localized title key, the group index
/// (`currentGroupIndex++` only when the list is non-empty, `:104`) and the
/// emote ids in the C# list order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmoteGroup {
    /// `Language.GetText("UI.EmoteCategory…")` (`UIEmotesMenu.cs:91-97`).
    pub title_key: &'static str,
    /// `_groupIndex` (`EmotesGroupListItem.cs:19`, `CompareTo` `:90-97`).
    pub index: i32,
    pub emotes: Vec<i32>,
}

/// The `NPC.downed*` / `Main.hardMode` / `DD2Event` gates the Critters and
/// Bosses lists read (`UIEmotesMenu.GetEmotesCritters` `:153-176`,
/// `GetEmotesBosses` `:178-283`). The page is rebuilt on every open
/// (`OnActivate` → `InitializePage`), so the flags are sampled once per open.
///
/// The seasonal boss flags (`downed_empress_of_light` and the Halloween /
/// Christmas pair/trio) are live `World` fields — `EmoteGates::from_world`
/// reads them (W4-f39 Phase B landed the five flags; the wheel samples them
/// per open), so the six gated emotes (143, 54, 55, 56, 57, 58) open from
/// their real world state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EmoteGates {
    /// `NPC.downedGoblins` (`:159`).
    pub goblins: bool,
    /// `NPC.downedFrost` (`:163`).
    pub frost: bool,
    /// `NPC.downedPirates` (`:167`, `:270`).
    pub pirates: bool,
    /// `NPC.downedMartians` (`:171`, `:274`).
    pub martians: bool,
    /// `NPC.downedBoss1` (`:181`).
    pub boss1: bool,
    /// `NPC.downedBoss2` (`:185`) — the port's `downed_eow` covers both the
    /// Eater and the Brain (`world_sim/npcs.rs:5295`/`:5322`).
    pub boss2: bool,
    /// `NPC.downedSlimeKing` (`:190`).
    pub slime_king: bool,
    /// `NPC.downedDeerclops` (`:194`).
    pub deerclops: bool,
    /// `NPC.downedQueenBee` (`:198`).
    pub queen_bee: bool,
    /// `NPC.downedBoss3` (`:202`).
    pub boss3: bool,
    /// `Main.hardMode` (`:206`).
    pub hard_mode: bool,
    /// `NPC.downedQueenSlime` (`:210`).
    pub queen_slime: bool,
    /// `NPC.downedMechBoss1` (`:214`).
    pub mech1: bool,
    /// `NPC.downedMechBoss3` (`:218`) — note the C# order: 3 before 2.
    pub mech3: bool,
    /// `NPC.downedMechBoss2` (`:222`).
    pub mech2: bool,
    /// `NPC.downedPlantBoss` (`:226`).
    pub plant: bool,
    /// `NPC.downedGolemBoss` (`:230`).
    pub golem: bool,
    /// `NPC.downedFishron` (`:234`).
    pub fishron: bool,
    /// `NPC.downedEmpressOfLight` (`:238`).
    pub empress: bool,
    /// `NPC.downedAncientCultist` (`:242`).
    pub cultist: bool,
    /// `NPC.downedMoonlord` (`:246`).
    pub moonlord: bool,
    /// `NPC.downedHalloweenTree` (`:250`).
    pub halloween_tree: bool,
    /// `NPC.downedHalloweenKing` (`:254`).
    pub halloween_king: bool,
    /// `NPC.downedChristmasTree` (`:258`).
    pub christmas_tree: bool,
    /// `NPC.downedChristmasIceQueen` (`:262`).
    pub christmas_ice_queen: bool,
    /// `NPC.downedChristmasSantank` (`:266`).
    pub christmas_santank: bool,
    /// `DD2Event.DownedInvasionAnyDifficulty` (`:278`, `DD2Event.cs:90-100`:
    /// T1 || T2 || T3).
    pub dd2_any: bool,
}

/// `UIEmotesMenu.InitializePage`'s seven `TryAddingList` calls
/// (`UIEmotesMenu.cs:90-97`): the rosters in the C# order, the Critters and
/// Bosses tails gated by the downed flags, an empty list skipped WITHOUT
/// consuming a group index (`:100-106`'s `ref currentGroupIndex++` inside
/// the non-empty arm). The per-row caps (10/10/11/8/9/7/8) are dead — the
/// `EmotesGroupListItem` ctor hard-overrides `maxEmotesPerRow = 14`
/// (`EmotesGroupListItem.cs:25`), so the port keeps one 14-wide lattice.
pub fn build_groups(gates: &EmoteGates) -> Vec<EmoteGroup> {
    let mut groups: Vec<EmoteGroup> = Vec::new();
    let mut next_index = 0i32;
    let mut add = |title_key: &'static str, emotes: Vec<i32>| {
        if !emotes.is_empty() {
            groups.push(EmoteGroup {
                title_key,
                index: next_index,
                emotes,
            });
            next_index += 1;
        }
    };
    // `GetEmotesGeneral` (`:108-116`).
    add(
        "UI.EmoteCategoryGeneral",
        vec![
            0, 1, 2, 3, 15, 136, 94, 16, 135, 134, 137, 138, 139, 17, 87, 88, 89, 91, 92, 93,
            8, 9, 10, 11, 14, 100, 146, 147, 148,
        ],
    );
    // `GetEmotesRPS` (`:118-121`).
    add("UI.EmoteCategoryRPS", vec![36, 37, 38, 33, 34, 35]);
    // `GetEmotesItems` (`:123-131`).
    add(
        "UI.EmoteCategoryItems",
        vec![
            7, 73, 74, 75, 76, 131, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 90, 132, 126, 127,
            128, 129, 149,
        ],
    );
    // `GetEmotesBiomesAndEvents` (`:133-141`).
    add(
        "UI.EmoteCategoryBiomesAndEvents",
        vec![
            22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 18, 19, 20, 21, 99, 4, 5, 6, 95, 96,
            97, 98,
        ],
    );
    // `GetEmotesTownNPCs` (`:143-151`).
    add(
        "UI.EmoteCategoryTownNPCs",
        vec![
            101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 113, 114, 115, 116,
            117, 118, 119, 120, 121, 122, 123, 124, 125, 130, 140, 141, 142, 145,
        ],
    );
    // `GetEmotesCritters` (`:153-176`): the 10 fixed ids, then the four
    // invasion-gated ones in the C# append order.
    let mut critters = vec![12, 13, 61, 62, 63, 67, 68, 69, 70, 72];
    if gates.goblins {
        critters.push(64);
    }
    if gates.frost {
        critters.push(66);
    }
    if gates.pirates {
        critters.push(65);
    }
    if gates.martians {
        critters.push(71);
    }
    add("UI.EmoteCategoryCritters", critters);
    // `GetEmotesBosses` (`:178-283`): the downed ladder in the C# if-order
    // (boss2 adds TWO ids; mech3 before mech2; pirates/martians reuse the
    // critter flags).
    let mut bosses: Vec<i32> = Vec::new();
    if gates.boss1 {
        bosses.push(39);
    }
    if gates.boss2 {
        bosses.push(40);
        bosses.push(41);
    }
    if gates.slime_king {
        bosses.push(51);
    }
    if gates.deerclops {
        bosses.push(150);
    }
    if gates.queen_bee {
        bosses.push(42);
    }
    if gates.boss3 {
        bosses.push(43);
    }
    if gates.hard_mode {
        bosses.push(44);
    }
    if gates.queen_slime {
        bosses.push(144);
    }
    if gates.mech1 {
        bosses.push(45);
    }
    if gates.mech3 {
        bosses.push(46);
    }
    if gates.mech2 {
        bosses.push(47);
    }
    if gates.plant {
        bosses.push(48);
    }
    if gates.golem {
        bosses.push(49);
    }
    if gates.fishron {
        bosses.push(50);
    }
    if gates.empress {
        bosses.push(143);
    }
    if gates.cultist {
        bosses.push(52);
    }
    if gates.moonlord {
        bosses.push(53);
    }
    if gates.halloween_tree {
        bosses.push(54);
    }
    if gates.halloween_king {
        bosses.push(55);
    }
    if gates.christmas_tree {
        bosses.push(56);
    }
    if gates.christmas_ice_queen {
        bosses.push(57);
    }
    if gates.christmas_santank {
        bosses.push(58);
    }
    if gates.pirates {
        bosses.push(59);
    }
    if gates.martians {
        bosses.push(60);
    }
    if gates.dd2_any {
        bosses.push(133);
    }
    add("UI.EmoteCategoryBosses", bosses);
    groups
}

/// A08-0323 — `UIEmotesMenu`'s scrollbar attach latch
/// (`UIEmotesMenu.cs:28,285-303`): `_isScrollbarAttached` starts false while
/// `InitializePage` leaves the list at `Width(-25, 1)` (`:63`); `Recalculate`
/// attaches when the scrollbar can scroll (width stays `-25`), and on the
/// attached -> not-scrollable edge removes the bar and sets the list to
/// `Width(0, 1)` (`:289-294`) until a later re-attach restores `-25`
/// (`:295-300`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScrollbarState {
    /// `_isScrollbarAttached == false` before any attach: list width `-25`.
    #[default]
    NeverAttached,
    /// `_isScrollbarAttached == true`: list width `-25`.
    Attached,
    /// Attached, then `!CanScroll`: list width `0` (widened by 25 px).
    Detached,
}

impl ScrollbarState {
    /// One `UIEmotesMenu.Recalculate` pass (`UIEmotesMenu.cs:287-301`).
    pub fn recalc(self, can_scroll: bool) -> Self {
        match (self, can_scroll) {
            (ScrollbarState::Attached, false) => ScrollbarState::Detached,
            (ScrollbarState::NeverAttached | ScrollbarState::Detached, true) => {
                ScrollbarState::Attached
            }
            (state, _) => state,
        }
    }

    /// The list's `Width(0, 1)` detach latch (`UIEmotesMenu.cs:293`).
    pub fn detached(self) -> bool {
        matches!(self, ScrollbarState::Detached)
    }
}

/// The bubble state — one `EmoteBubble` instance (the by-ID map folds to a
/// list; the cap mirrors `byID`'s unbounded growth bounded by the
/// lifetimes).
#[derive(Clone, Debug)]
pub struct EmoteBubble {
    pub id: u32,
    pub emote: i32,
    /// Anchored to the local player (`WorldUIAnchor(Main.LocalPlayer)`).
    /// Kept as the `anchor_kind == 1 && anchor_index == local` shortcut the
    /// draw and `OnBubbleChange` read; the net anchor fields below carry
    /// the full `WorldUIAnchor` for the `91`-synced peer/NPC bubbles.
    pub anchored_to_player: bool,
    /// The `91` anchor kind (`MessageBuffer.cs:3488-3514`): 0 NPC,
    /// 1 Player, 2 Projectile. The local wheel bubbles are kind 1.
    pub anchor_kind: u8,
    /// The anchor entity's `whoAmI` (the local player's slot for the wheel
    /// bubbles, the host's slot index for the `91`-synced ones) or, for a
    /// kind-2 projectile anchor, the full 32-bit `ProjectileKey`.
    pub anchor_index: u32,
    pub life_time: i32,
    pub life_time_start: i32,
    pub frame: i32,
    pub frame_counter: i32,
}

/// `EmoteBubble.byID` + `NextID`.
#[derive(Default)]
pub struct EmoteSystem {
    pub bubbles: Vec<EmoteBubble>,
    next_id: u32,
    /// `Main.netMode` mirror (`0` single-player, `1` client, `2` host):
    /// `EmoteBubble.NewBubble` returns `-1` at `netMode == 1`
    /// (`EmoteBubble.cs:82-85`), so [`Self::new_bubble`]/[`Self::new_bubble_on`]
    /// refuse while a client. Synced from the live `NetRole` in `poll_net`.
    pub net_mode: u8,
    /// The `UIEmotesMenu` wheel state: open + the scroll offset.
    pub menu_open: bool,
    /// `UIScrollbar._viewPosition` in PIXELS (`UIList.DrawSelf`'s
    /// `_innerList.Top = -GetValue()`, `UIList.cs:181-183`) - W4-g54 replaces
    /// the flat-roster row count with the real grouped-list scroll.
    pub scroll: f32,
    /// `InitializePage`'s seven `EmotesGroupListItem`s
    /// (`UIEmotesMenu.cs:90-97`), rebuilt on every open from the downed
    /// flags — the page the draw/hit/scroll all read.
    pub groups: Vec<EmoteGroup>,
    /// A08-0323 — `UIEmotesMenu._isScrollbarAttached` and its list-width
    /// latch (`UIEmotesMenu.cs:28,63,285-303`), advanced each tick by
    /// `App::clamp_emote_scroll`; starts un-attached on every open.
    pub scrollbar_state: ScrollbarState,
    /// The shared `EmoteButton._frameCounter` (`EmoteButton.cs:20`,
    /// `UpdateFrame` `:38-44`): every button on the page ticks the same
    /// 0..19 counter (the page is rebuilt on open, so they all start at 0
    /// together — `UIEmotesMenu.OnActivate` `:30-44`). A08-0238: ticked by
    /// [`Self::update_buttons`] from the UI update (`Main.UpdateUIStates`
    /// `:17314` -> `EmoteButton.Update` `:46-50`), not by the world-step
    /// `EmoteBubble.UpdateAll` — so the blink keeps running on a paused frame.
    pub button_tick: i32,
    /// The hovered cell (`EmoteButton._hovered`, `MouseOver`/`MouseOut`
    /// `:78-89`) - the port's hover-edge tracker for the sound-12 cue
    /// (`loop.rs`'s `CursorMoved`, the Bug-17 front-end pattern); the draw
    /// derives its highlight from the pointer directly (house style).
    pub hover: Option<i32>,
    /// `Main.emoteMouseOver` — the inventory emote button's hover latch for
    /// `Main.DoStatefulTickSound(ref emoteMouseOver, flag)`
    /// (`Main.cs:43540`). The click itself plays its own sound 12
    /// (`:43536`), so a faithful first-hover frame emits the hover tick AND
    /// the click tick. `#[derive(Default)]` starts it clear.
    pub emote_button_mouse_over: bool,
    /// `UIEmotesMenu` Back panel's `FadedMouseOver` hover latch
    /// (`UIEmotesMenu.cs:311-316`): the sound-12 enter edge reads/writes it
    /// (App hover tick, the achievements twin `achievements_back_sounded`).
    pub back_hovered: bool,
    /// `FadedMouseOut`'s persistent `*0.8` restore (`UIEmotesMenu.cs:318-322`):
    /// set on the first Back hover-out, sticky until the wheel closes.
    pub back_faded: bool,
    /// `UIScrollbar._isHoveringOverHandle` (`UIScrollbar.cs:116-121`): the
    /// wheel scrollbar's handle-hover latch, updated by the App hover tick
    /// (sound 12 on the false→true edge) and read by the draw for the tint.
    pub scroll_handle_hover: bool,
    /// `UIScrollbar._isDragging` (`UIScrollbar.cs:109`/`:123`), synced from
    /// the App's `emote_scroll_drag` latch so a dragged handle draws at 1.0.
    pub scroll_dragging: bool,
    /// A08-0012: the host-side `91 SyncEmoteBubble` outbox.
    /// `EmoteBubble.NewBubble`/`NewBubbleNPC` send `NetMessage.SendData(91,
    /// -1, -1, null, id)` at `netMode == 2` (`EmoteBubble.cs:89-92`,
    /// `:107-110`), serialising `EmoteBubble.byID[id]` at send time
    /// (`NetMessage.cs:1320-1348`). The queue carries the bubble ids;
    /// `App::drain_emote_outbox` (in `net_tick`) resolves the live bubbles
    /// and broadcasts them.
    pub emote_outbox: Vec<u32>,
}

impl EmoteGates {
    /// The world's downed flags (`NPC.downed*` statics → the port's `World`
    /// fields, `tr-core/src/world.rs:192-237`/`:368`/`:401-404`/`:450-452`).
    /// `DD2Event.DownedInvasionAnyDifficulty` is `T1 || T2 || T3`
    /// (`DD2Event.cs:90-100`).
    pub fn from_world(w: &tr_core::World) -> Self {
        Self {
            goblins: w.downed_goblins,
            frost: w.downed_frost,
            pirates: w.downed_pirates,
            martians: w.downed_martians,
            boss1: w.downed_eoc,
            boss2: w.downed_eow,
            slime_king: w.downed_slime_king,
            deerclops: w.downed_deerclops,
            queen_bee: w.downed_queen_bee,
            boss3: w.downed_skeletron,
            hard_mode: w.hard_mode,
            queen_slime: w.downed_queen_slime,
            mech1: w.downed_mech_boss1,
            mech3: w.downed_mech_boss3,
            mech2: w.downed_mech_boss2,
            plant: w.downed_plant_boss,
            golem: w.downed_golem,
            fishron: w.downed_fishron,
            empress: w.downed_empress_of_light,
            cultist: w.downed_ancient_cultist,
            moonlord: w.downed_moon_lord,
            halloween_tree: w.downed_halloween_tree,
            halloween_king: w.downed_halloween_king,
            christmas_tree: w.downed_christmas_tree,
            christmas_ice_queen: w.downed_christmas_ice_queen,
            christmas_santank: w.downed_christmas_santank,
            dd2_any: w.dd2_downed_t1 || w.dd2_downed_t2 || w.dd2_downed_t3,
        }
    }
}

impl EmoteSystem {
    /// `UIEmotesMenu.OnActivate`'s rebuild (`UIEmotesMenu.cs:30-44`): the page
    /// is rebuilt from scratch on every open (`InitializePage`'s seven
    /// `TryAddingList` calls, `:90-97`), so the wheel's scroll starts at 0
    /// (`UIList`'s fresh `UIScrollbar`, `_viewPosition = 0`).
    pub fn open_with(&mut self, gates: &EmoteGates) {
        self.menu_open = true;
        self.scroll = 0.0;
        self.groups = build_groups(gates);
        // The rebuilt page's buttons all start their frame counter at 0
        // (`InitializePage`'s fresh `EmoteButton`s, `EmoteButton.cs:20`).
        self.button_tick = 0;
        self.hover = None;
        // `IngameFancyUI.OpenUIState(new UIEmotesMenu())` builds a fresh
        // state, so the Back panel's `FadedMouse*` latches and the scrollbar
        // handle hover/drag flags start clear.
        self.back_hovered = false;
        self.back_faded = false;
        self.scroll_handle_hover = false;
        self.scroll_dragging = false;
        self.scrollbar_state = ScrollbarState::NeverAttached;
    }

    /// [`open_with`](Self::open_with) with every gate closed — the fresh
    /// world's page (6 groups, no Bosses).
    pub fn open(&mut self) {
        self.open_with(&EmoteGates::default());
    }

    /// `UIEmotesMenu`'s close (`IngameFancyUI.Close` `:162-188` / the pick and
    /// Back arms `EmoteButton.cs:91-96`, `UIEmotesMenu.cs:305-309`): the
    /// state drops with the panel.
    pub fn close(&mut self) {
        self.menu_open = false;
        self.scroll = 0.0;
        self.hover = None;
        self.back_hovered = false;
        self.back_faded = false;
        self.scroll_handle_hover = false;
        self.scroll_dragging = false;
        self.scrollbar_state = ScrollbarState::NeverAttached;
    }

    /// The wheel scroll (`UIList.ScrollWheel`, `UIList.cs:109-114`:
    /// `_scrollbar.ViewPosition -= evt.ScrollWheelValue`) in PIXELS, clamped
    /// by the `ViewPosition` setter (`UIScrollbar.cs:45`:
    /// `MathHelper.Clamp(value, 0, maxViewSize - viewSize)`). `max_scroll`
    /// is the caller's `ui::emotes::max_scroll` over the rebuilt page.
    pub fn scroll_by(&mut self, delta: f32, max_scroll: f32) {
        self.scroll = (self.scroll - delta).clamp(0.0, max_scroll.max(0.0));
    }

    /// `UIScrollbar.LeftMouseDown`'s track jump (`UIScrollbar.cs:138-143`)
    /// and drag (`:109-112`) share the clamp — the caller computes the value
    /// through `panel::scrollbar_jump_value`/`scrollbar_drag_value`.
    pub fn scroll_to(&mut self, value: f32, max_scroll: f32) {
        self.scroll = value.clamp(0.0, max_scroll.max(0.0));
    }
}

impl EmoteSystem {
    /// `EmoteBubble.NewBubble` (`EmoteBubble.cs:80-95`) +
    /// `MakeLocalPlayerEmote`'s 360-tick arm (`:229`): a bubble on the local
    /// player. The host/SP local slot is 0, so `(kind 1, index 0)` is
    /// `new WorldUIAnchor(Main.LocalPlayer)` for those modes (`new_bubble_on`
    /// takes the explicit slot for the net path). A CLIENT must not create a
    /// bubble — `NewBubble` returns -1 at `netMode == 1` (`:82-85`), so this
    /// refuses while `net_mode == 1`; `MakeLocalPlayerEmote`/`EmojiCommand`/
    /// `RockPaperScissorsCommand` send message `120` instead
    /// (`EmoteBubble.cs:223-237`, `EmojiCommand.cs:76-87`,
    /// `RockPaperScissorsCommand.cs:20-28`); the caller routes through
    /// `C2s::Emoji` and the host's `120` arm (c0620).
    pub fn new_bubble(&mut self, emote: i32) {
        if self.net_mode == 1 {
            return;
        }
        let _ = self.new_bubble_on(emote, 1, 0, 0);
    }

    /// `EmoteBubble.NewBubble(emoticon, anchor, time)` with an explicit
    /// `SerializeNetAnchor` pair (W4-g50): the wheel's local bubbles are
    /// kind 1 / the local slot; the `120` host arm anchors on the sender's
    /// slot. The id is the port's local `NextID` — the host's `91` sync
    /// carries its own ids through [`Self::upsert_net`].
    pub fn new_bubble_on(
        &mut self,
        emote: i32,
        anchor_kind: u8,
        anchor_index: u32,
        local_id: u16,
    ) -> Option<u32> {
        // `EmoteBubble.NewBubble`'s client gate (`EmoteBubble.cs:82-85`):
        // `if (Main.netMode == 1) return -1;` — no id is consumed.
        if self.net_mode == 1 {
            return None;
        }
        // `EmoteBubble.AssignNewID` (`:75-78`): `NextID++` with the default 0,
        // so the first id is 0.
        let id = self.next_id;
        self.next_id += 1;
        self.bubbles.push(EmoteBubble {
            id,
            emote,
            anchored_to_player: anchor_kind == 1 && anchor_index == local_id as u32,
            anchor_kind,
            anchor_index,
            life_time: 360,
            life_time_start: 360,
            frame: 0,
            frame_counter: 0,
        });
        // `if (Main.netMode == 2) NetMessage.SendData(91, -1, -1, null, id)`
        // (`EmoteBubble.cs:89-92`, A08-0012): the host queues the bubble for
        // the client fan-out, drained in `net_tick`.
        if self.net_mode == 2 {
            self.emote_outbox.push(id);
        }
        self.on_bubble_change(id);
        Some(id)
    }

    /// `EmoteBubble.NewBubble(emoticon, new WorldUIAnchor(npc), time)` for an
    /// NPC-anchored bubble (`SerializeNetAnchor` kind 0 = NPC, index =
    /// `whoAmI`) with an explicit lifetime (e.g. the DD2 Kobold Walker's
    /// `NewBubble(3, new WorldUIAnchor(this), 60)`, `NPC.cs:68383`).
    pub fn new_bubble_npc(&mut self, emote: i32, anchor_index: u32, life_time: i32) {
        // `EmoteBubble.NewBubbleNPC`: `if (Main.netMode == 1) return -1;`
        // (`EmoteBubble.cs:99-102`).
        if self.net_mode == 1 {
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        self.bubbles.push(EmoteBubble {
            id,
            emote,
            anchored_to_player: false,
            anchor_kind: 0,
            anchor_index,
            life_time,
            life_time_start: life_time,
            frame: 0,
            frame_counter: 0,
        });
        // `if (Main.netMode == 2) NetMessage.SendData(91, -1, -1, null, id)`
        // (`EmoteBubble.cs:107-110`, A08-0012): the host queues the NPC-anchored
        // bubble for the client fan-out, drained in `net_tick`.
        if self.net_mode == 2 {
            self.emote_outbox.push(id);
        }
        self.on_bubble_change(id);
    }

    /// `EmoteBubble.OnBubbleChange` (`:207-221`): every OTHER bubble on the
    /// same anchor entity pops out — the C# assigns `lifeTime = 6`
    /// unconditionally (`:218`), even for a bubble already inside its
    /// closing pop. The anchor match is the full (kind, index) pair.
    pub fn on_bubble_change(&mut self, id: u32) {
        let Some(anchor) = self
            .bubbles
            .iter()
            .find(|b| b.id == id)
            .map(|b| (b.anchor_kind, b.anchor_index))
        else {
            return;
        };
        // `EmoteBubble.cs:210`: only an Entity anchor that is a Player takes
        // the pop arm (`anchor_kind == 1` in the port's anchor encoding).
        if anchor.0 != 1 {
            return;
        }
        for b in &mut self.bubbles {
            if (b.anchor_kind, b.anchor_index) == anchor && b.id != id {
                b.life_time = 6;
            }
        }
    }

    /// The `91 SyncEmoteBubble` reader's upsert
    /// (`MessageBuffer.cs:3480-3534`, `:3517-3533`): a new id lands with the
    /// wire's lifetime/emote/anchor; an existing id refreshes all four
    /// (`lifeTime`, `lifeTimeStart`, `emote`, `anchor`) and keeps its frame
    /// state. `OnBubbleChange` fires either way (`:3531`). `local_id` is
    /// the receiving client's slot — a kind-1 anchor on it is the local
    /// player (the anchor rebuild is `MessageBuffer.cs:3488-3514`). The C#
    /// `byID` (`Dictionary<int, EmoteBubble>`) keys the raw signed int and
    /// would store a negative wire id under its own key; the port's bubble
    /// ids are `u32`, so a negative id is dropped as a deliberate hardening
    /// deviation for malformed/overflowed `91` ids (A08-0236).
    pub fn upsert_net(&mut self, b: &crate::net::EmoteBubble, local_id: u16) {
        if b.id < 0 {
            return;
        }
        let id = b.id as u32;
        let anchored = b.anchor_kind == 1 && b.anchor_index == local_id as u32;
        if let Some(existing) = self.bubbles.iter_mut().find(|x| x.id == id) {
            existing.life_time = b.life_time as i32;
            existing.life_time_start = b.life_time as i32;
            existing.emote = b.emote;
            existing.anchor_kind = b.anchor_kind;
            existing.anchor_index = b.anchor_index;
            existing.anchored_to_player = anchored;
        } else {
            self.bubbles.push(EmoteBubble {
                id,
                emote: b.emote,
                anchored_to_player: anchored,
                anchor_kind: b.anchor_kind,
                anchor_index: b.anchor_index,
                life_time: b.life_time as i32,
                life_time_start: b.life_time as i32,
                frame: 0,
                frame_counter: 0,
            });
        }
        self.on_bubble_change(id);
    }

    /// The `91` removal arm (`MessageBuffer.cs:3490-3495`): the id leaves
    /// the by-ID map. C# removes `byID[num244]` verbatim (a negative key
    /// would remove a negative-keyed entry); the port drops negative ids as
    /// a deliberate hardening deviation for malformed/overflowed `91` ids
    /// (A08-0236).
    pub fn remove_net(&mut self, id: i32) {
        if id < 0 {
            return;
        }
        self.bubbles.retain(|b| b.id != id as u32);
    }

    /// `EmoteBubble.UpdateAll` (`:43-62`) over `Update` (`:139-149`): the
    /// lifetime tick with the short-circuit frame advance (`--lifeTime > 0
    /// && ++frameCounter >= 8`, `frameSpeed = 8` `:29`) and the expired
    /// cleanup. A08-0238: does NOT tick the wheel buttons — their
    /// `EmoteButton.Update` (`EmoteButton.cs:46-50`) belongs to the UI update
    /// (`Self::update_buttons`), above the pause gate.
    pub fn update_all(&mut self) {
        for b in &mut self.bubbles {
            b.life_time -= 1;
            if b.life_time > 0 {
                b.frame_counter += 1;
                if b.frame_counter >= 8 {
                    b.frame_counter = 0;
                    b.frame += 1;
                    if b.frame >= 2 {
                        b.frame = 0;
                    }
                }
            }
        }
        self.bubbles.retain(|b| b.life_time > 0);
    }

    /// `EmoteButton.Update` -> `UpdateFrame` (`EmoteButton.cs:38-50`), called
    /// from `Main.UpdateUIStates` (`Main.cs:17314`) -> `InGameUI.Update`
    /// (`:17775`) on every accepted non-capturing update, above the
    /// focus/pause returns — so the wheel buttons keep blinking while the
    /// world is paused (`A08-0238`). Buttons exist only while the wheel is
    /// open (`open_with` rebuilds them at 0, `UIEmotesMenu.OnActivate`).
    pub fn update_buttons(&mut self) {
        if !self.menu_open {
            return;
        }
        self.button_tick += 1;
        if self.button_tick >= 20 {
            self.button_tick = 0;
        }
    }

    /// `EmoteButton.GetFrame`'s hover-frame pick (`:32-36`): frame 1 while
    /// the shared counter is in the second half of its 20-tick cycle
    /// (`_frameCounter >= 10`) — the button's idle blink, NOT the hover
    /// highlight (that is the border tint, `DrawSelf` `:63-69`).
    pub fn button_frame(&self) -> i32 {
        i32::from(self.button_tick >= 10)
    }
}

impl EmoteBubble {
    /// `EmoteBubble.Draw`'s pop gate (`EmoteBubble.cs:167`): the first and
    /// last 6 ticks of the lifetime draw the closed shell only —
    /// `lifeTime < 6 || lifeTimeStart - lifeTime < 6`. S1-E-26 wave B:
    /// extracted from the draw closure so the gate is unit-testable
    /// without a renderer.
    pub fn popping(&self) -> bool {
        self.life_time < 6 || self.life_time_start - self.life_time < 6
    }

    /// The shell frame's column (`EmoteBubble.cs:168`): column 0 while
    /// popping, column 1 (the open bubble) otherwise — always row 0.
    pub fn shell_column(&self) -> i32 {
        i32::from(!self.popping())
    }

    /// The emote sprite's sheet cell (`EmoteBubble.cs:184`):
    /// `Frame(8, EMOTE_SHEET_VERTICAL_FRAMES, emote*2%8 + frame,
    /// 1 + emote/4)` — each emote owns two adjacent columns (its two
    /// animation frames) in row `1 + emote/4`. Only meaningful for
    /// `emote >= 0` (`:177`); the 1.4.6.2 `Draw` has no `-1` NPC-head arm
    /// (the sprite arm is the only emote draw).
    pub fn emote_frame(&self) -> (i32, i32) {
        ((self.emote * 2) % 8 + self.frame, 1 + self.emote / 4)
    }
}

/// `EmoteBubble.Draw`'s 87/89 un-flip (`EmoteBubble.cs:179-183`): the
/// confused (87) and sleep (89) emotes keep their orientation when the
/// anchor faces right — the horizontal flip is cleared and the sprite
/// shifts 4 px right instead. Applies to the emote sprite only, after
/// the shell drew with the original flip (`:176`).
pub fn bubble_unflips(emote: i32, flip: bool) -> bool {
    flip && (emote == 87 || emote == 89)
}

/// The emote id from the `/emoji` argument — the numeric form or the
/// localized emoji name (`EmojiCommand.ProcessOutgoingMessage` `:46-89`: the
/// int parse first, then the `_byName` table built from
/// `Lang.GetEmojiName(i)`; `LocalizedText.EqualsCommand` lower-cases the
/// argument and compares `Value`/`EnglishValue`).
pub fn resolve(arg: &str) -> Option<i32> {
    // `int.TryParse` (`EmojiCommand.cs:54`) uses `NumberStyles.Integer`,
    // whose leading/trailing whitespace is only the ASCII set U+0009..U+000D
    // and U+0020 (NOT Unicode whitespace: `str::trim` would also accept an
    // NBSP/ideographic space and play an emote C# rejects) — A08-0239.
    let trimmed = arg.trim_matches(|c: char| matches!(c, '\u{0009}'..='\u{000D}' | ' '));
    if let Ok(id) = trimmed.parse::<i32>() {
        return (0..EMOTE_COUNT).contains(&id).then_some(id);
    }
    // `LocalizedText.EqualsCommand` (`LocalizedText.cs:176-184`):
    // `text = text.ToLower(); if (!(text == Value)) return text == EnglishValue;
    // return true;` — ONLY the argument is lower-cased; the row's `Value` and
    // `EnglishValue` are compared verbatim.
    let lower = arg.to_lowercase();
    for (id, name) in EMOTE_NAMES.iter() {
        let key = format!("EmojiName.{name}");
        // `EmojiCommand.Initialize` (`EmojiCommand.cs:23-30`) skips
        // `LocalizedText.Empty`; a key the active culture lacks is not in
        // `_byName`. `lang::text` answers the bare key for a missing row
        // (`LanguageManager.GetTextValue`), so gate on `exists` first.
        if !crate::lang::exists(&key) {
            continue;
        }
        let value = crate::lang::text(&key);
        if value == lower {
            return Some(*id);
        }
        // `LocalizedText.EqualsCommand`'s `EnglishValue` fallback
        // (`LocalizedText.cs:181`, `text == EnglishValue`): under a
        // non-English culture `/emoji heart` still matches the en-US row.
        if let Some(english) = crate::lang::english_text(&key) {
            if english == lower {
                return Some(*id);
            }
        }
    }
    None
}

/// `UIEmotesMenu.GetEmotesBosses`' seasonal tail (`UIEmotesMenu.cs:250-
/// 268`): the five event-boss emotes gated by the seasonal downed flags
/// — `downedHalloweenTree` → 54 (MourningWood), `downedHalloweenKing` →
/// 55 (Pumpking), `downedChristmasTree` → 56 (Everscream),
/// `downedChristmasIceQueen` → 57 (IceQueen), `downedChristmasSantank` →
/// 58 (SantaNK1). W4-f39 Phase B landed the five flags on `World`
/// (`world.rs:249-253`, persisted `.trwld` v18 + the C# `.wld` flags
/// 1347-1351/1386-1387); this is the gate table the wheel reads.
///
/// CO-LANE HAND-OFF (W4-g54): the wheel is now the gated build and its
/// `EmoteGates::from_world` reads the live `w.downed_*` fields (the g54
/// merge has landed), so this table is the 1:1 reference the wheel follows.
pub fn seasonal_boss_emote_gates(w: &tr_core::World) -> [(i32, bool); 5] {
    [
        (54, w.downed_halloween_tree),
        (55, w.downed_halloween_king),
        (56, w.downed_christmas_tree),
        (57, w.downed_christmas_ice_queen),
        (58, w.downed_christmas_santank),
    ]
}

/// The Guide's seasonal help-text gates (`Main.cs:40819`/`:40824`, the
/// `GetGuideHelpText` chain): `helpText == 1155 && hardMode &&
/// downedGolemBoss && !downedHalloweenTree && !downedHalloweenKing`
/// answers `GuideHelpTextSpecific.Help_1155` (the Pumpkin Medallion
/// hint); `1156` with the three Christmas flags down answers
/// `Help_1156` (the Naughty Present hint). The port has NO helpText
/// machine yet (the Guide's help cycle is unported) — these are the
/// pure gates the future machine reads, kept 1:1 with the source so the
/// five Phase-B flags have their second consumer cited. The keys live
/// in the Town resource group (`en-US.Town.json:1352`).
pub fn seasonal_help_text_gate(w: &tr_core::World, help_text: i32) -> Option<&'static str> {
    if help_text == 1155
        && w.hard_mode
        && w.downed_golem
        && !w.downed_halloween_tree
        && !w.downed_halloween_king
    {
        return Some("GuideHelpTextSpecific.Help_1155");
    }
    if help_text == 1156
        && w.hard_mode
        && w.downed_golem
        && !w.downed_christmas_ice_queen
        && !w.downed_christmas_tree
        && !w.downed_christmas_santank
    {
        return Some("GuideHelpTextSpecific.Help_1156");
    }
    None
}

/// The per-player values `EmoteBubble.PickNPCEmote`'s probes read from
/// `Player plr = Main.player[Player.FindClosest(anchor.Center, 0, 0)]`
/// (`EmoteBubble.cs:241`), resolved once from either the local session
/// player + `SceneMetrics` or a `remote_players` snapshot (zones from
/// `36 SyncPlayerZone`, buffs from `50 PlayerBuffs`, held item from
/// `5 SyncEquipment`). A08-0065.
#[derive(Clone, Copy, Debug, Default)]
pub struct NpcEmotePlayer {
    pub x: f32,
    pub y: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub hp: i32,
    pub stat_life_max2: i32,
    pub on_fire: bool,
    pub on_fire2: bool,
    pub poisoned: bool,
    pub held_item_kind: i32,
    pub zone_hallow: bool,
    pub zone_corrupt: bool,
    pub zone_crimson: bool,
    pub zone_jungle: bool,
    pub zone_snow: bool,
    pub zone_desert: bool,
}

impl NpcEmotePlayer {
    /// The local session player: `Player.Center` + the live `SceneMetrics`
    /// zone flags (the per-tick `Player.cs:16803-16809` copy).
    pub fn from_local(
        p: &crate::player::Player,
        scene: &tr_core::scene::SceneMetrics,
    ) -> Self {
        let (center_x, center_y) = p.center();
        Self {
            x: p.x,
            y: p.y,
            center_x,
            center_y,
            hp: p.hp,
            stat_life_max2: p.stat_life_max2,
            on_fire: p.on_fire,
            on_fire2: p.on_fire2,
            poisoned: p.poisoned,
            held_item_kind: p.held_item_kind as i32,
            zone_hallow: scene.zone_hallow,
            zone_corrupt: scene.zone_corrupt,
            zone_crimson: scene.zone_crimson,
            zone_jungle: scene.zone_jungle,
            zone_snow: scene.zone_snow,
            zone_desert: scene.zone_desert,
        }
    }

    /// A synced remote peer (`PlayerNet`). `onFire`/`onFire2`/`poisoned`
    /// mirror `Player.UpdateBuffs`' buff ids 24/39/20 (`Player.cs:11790-
    /// 11845`); the zone bits are the `Player.cs:3426-3575` getters
    /// (`zone1[1]` Corrupt, `[2]` Hallow, `[4]` Jungle, `[5]` Snow,
    /// `[6]` Crimson, `zone2[5]` Desert).
    pub fn from_peer(peer: &crate::net::PlayerNet) -> Self {
        let (_, _, w, h) = peer.hitbox();
        let held_slot = (peer.selected as u8).min(58);
        let held = peer
            .inventory
            .get(&(held_slot as i16))
            .filter(|it| it.kind > 0 && it.stack > 0)
            .map_or(0, |it| it.kind as i32);
        Self {
            x: peer.x,
            y: peer.y,
            center_x: peer.x + (w / 2) as f32,
            center_y: peer.y + (h / 2) as f32,
            hp: peer.hp,
            stat_life_max2: peer.stat_life_max2,
            on_fire: peer.buffs.contains(&24),
            on_fire2: peer.buffs.contains(&39),
            poisoned: peer.buffs.contains(&20),
            held_item_kind: held,
            zone_hallow: peer.zone.zone1.get(2),
            zone_corrupt: peer.zone.zone1.get(1),
            zone_crimson: peer.zone.zone1.get(6),
            zone_jungle: peer.zone.zone1.get(4),
            zone_snow: peer.zone.zone1.get(5),
            zone_desert: peer.zone.zone2.get(5),
        }
    }
}

/// `Player.FindClosest(anchor.Center, 0, 0)` (`Player.cs:4937-4962`) over
/// the local session slot and the synced `remote_players` peers: the first
/// active slot is the fallback, then the nearest `active && !dead` player
/// by Manhattan centre distance (strict `<` in ascending slot order wins
/// ties). A08-0065.
pub fn nearest_npc_emote_player(
    local: &crate::player::Player,
    scene: &tr_core::scene::SceneMetrics,
    remote_players: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    local_id: u32,
    anchor_center: (f32, f32),
) -> NpcEmotePlayer {
    // Single-player fast path: the local slot is the only active player, so
    // `FindClosest` returns it (even when dead: the first-active fallback).
    if remote_players
        .keys()
        .all(|&id| id == local_id || id >= 255)
    {
        return NpcEmotePlayer::from_local(local, scene);
    }
    let mut slots: Vec<(u32, NpcEmotePlayer, bool)> =
        Vec::with_capacity(1 + remote_players.len());
    if local_id < 255 {
        slots.push((local_id, NpcEmotePlayer::from_local(local, scene), local.dead));
    }
    for (&id, peer) in remote_players {
        if id == local_id || id >= 255 {
            continue;
        }
        slots.push((id, NpcEmotePlayer::from_peer(peer), peer.dead || peer.hp <= 0));
    }
    slots.sort_unstable_by_key(|s| s.0);
    let mut best_i = 0usize;
    let mut best = -1.0f32;
    for (i, (_, view, dead)) in slots.iter().enumerate() {
        if *dead {
            continue;
        }
        let d = (view.center_x - anchor_center.0).abs()
            + (view.center_y - anchor_center.1).abs();
        if best == -1.0 || d < best {
            best = d;
            best_i = i;
        }
    }
    slots.get(best_i).map(|s| s.1).unwrap_or_default()
}

/// The live-world snapshot `EmoteBubble.PickNPCEmote` (`EmoteBubble.cs:239-1009`)
/// probes read. `player` is the `Player.FindClosest(anchor.Center, 0, 0)`
/// result (see [`nearest_npc_emote_player`], A08-0065); `expert_mode` is
/// `Main.expertMode` (`Main.cs:2899`, the emote-59 gate, A08-0066).
pub struct NpcEmoteProbe<'a> {
    pub world: &'a tr_core::World,
    pub player: NpcEmotePlayer,
    pub npcs: &'a [crate::npc::Npc],
    /// `BirthdayParty.PartyIsUp` (`world_events::party_is_up`).
    pub party_is_up: bool,
    /// `Main.cloudBGActive` (the live cloud-field mirror).
    pub cloud_bg_active: f32,
    pub expert_mode: bool,
}

/// `EmoteBubble.PickNPCEmote` (`EmoteBubble.cs:239-299`): the probe list order
/// and every `Main.rand` draw follow the C# exactly. `anchor_index` is the
/// anchoring NPC slot (`Main.npc[anchor]`), `other_index` the optional `other`
/// WorldUIAnchor's NPC. Returns 0 when the list is empty (`NewBubbleNPC`
/// builds the bubble with emote 0 before the pick).
pub fn pick_npc_emote(
    rng: &mut tr_core::UnifiedRandom,
    p: &NpcEmoteProbe,
    anchor_index: u32,
    other_index: Option<u32>,
) -> i32 {
    let Some(anchor) = p.npcs.get(anchor_index as usize) else {
        return 0;
    };
    let other = other_index.and_then(|i| p.npcs.get(i as usize));
    let mut list: Vec<i32> = Vec::new();
    let boss_active = p.npcs.iter().any(|n| n.hp > 0 && n.boss);
    if !boss_active {
        if rng.next_max(3) == 0 {
            probe_town_npcs(&mut list, p, anchor);
        }
        if rng.next_max(3) == 0 {
            probe_emotions(&mut list, p, rng);
        }
        if rng.next_max(3) == 0 {
            probe_biomes(&mut list, p);
        }
        if rng.next_max(2) == 0 {
            probe_critters(&mut list, p, anchor, rng);
        }
        if rng.next_max(2) == 0 {
            probe_items(&mut list, p);
        }
        if rng.next_max(5) == 0 {
            probe_bosses(&mut list, p, rng);
        }
        if rng.next_max(2) == 0 {
            probe_debuffs(&mut list, p, anchor, rng);
        }
        if rng.next_max(2) == 0 {
            probe_events(&mut list, p, rng);
        }
        if rng.next_max(2) == 0 {
            probe_weather(&mut list, p);
        }
        probe_exceptions(&mut list, p, anchor, other);
    } else {
        list.extend_from_slice(&[16, 1, 2, 91, 93, 84, 84]);
    }
    if list.is_empty() {
        0
    } else {
        let idx = rng.next_max(list.len() as i32) as usize;
        list[idx]
    }
}

/// `ProbeTownNPCs` (`EmoteBubble.cs:410-431`) over `NPCID.Sets.FaceEmote`
/// (`NPCID.cs:4835`): the non-zero rows in ascending NPCID order (the
/// `for k = 0..NPCID.Count` scan, `CountNPCs[k] > 0 && k != type`).
fn probe_town_npcs(list: &mut Vec<i32>, p: &NpcEmoteProbe, anchor: &crate::npc::Npc) {
    const FACE_EMOTE: [(i32, i32); 28] = [
        (17, 101),
        (18, 102),
        (19, 103),
        (20, 104),
        (22, 105),
        (37, 106),
        (38, 107),
        (54, 108),
        (107, 109),
        (108, 110),
        (124, 111),
        (142, 112),
        (160, 113),
        (178, 114),
        (207, 115),
        (208, 116),
        (209, 117),
        (227, 118),
        (228, 119),
        (229, 120),
        (353, 121),
        (368, 122),
        (369, 123),
        (441, 125),
        (453, 124),
        (588, 140),
        (633, 141),
        (663, 145),
    ];
    let anchor_type = anchor.kind.cs_id() as i32;
    let mut present = [false; 700];
    for n in p.npcs {
        if n.hp > 0 {
            let t = n.kind.cs_id() as usize;
            if t < present.len() {
                present[t] = true;
            }
        }
    }
    for (k, emote) in FACE_EMOTE {
        if k != anchor_type && present[k as usize] {
            list.push(emote);
        }
    }
}

/// `ProbeEmotions` (`EmoteBubble.cs:538-562`).
fn probe_emotions(list: &mut Vec<i32>, p: &NpcEmoteProbe, rng: &mut tr_core::UnifiedRandom) {
    list.extend_from_slice(&[0, 1, 2, 3, 15, 16, 17, 87, 91, 136, 134, 135, 137, 138, 139]);
    if p.world.blood_moon && !p.world.day_time {
        let choices = [16, 1, 138];
        let item = choices[rng.next_max(3) as usize];
        list.push(item);
        list.push(item);
        list.push(item);
    }
}

/// `ProbeBiomes` (`EmoteBubble.cs:433-479`).
fn probe_biomes(list: &mut Vec<i32>, p: &NpcEmoteProbe) {
    let w = p.world;
    let py16 = (p.player.y / 16.0) as f64;
    if py16 < w.world_surface * 0.45 {
        list.push(22);
    } else if py16 > w.rock_layer + (w.height / 2) as f64 - 100.0 {
        list.push(31);
    } else if py16 > w.rock_layer {
        list.push(30);
    } else if p.player.zone_hallow {
        list.push(27);
    } else if p.player.zone_corrupt {
        list.push(26);
    } else if p.player.zone_crimson {
        list.push(25);
    } else if p.player.zone_jungle {
        list.push(24);
    } else if p.player.zone_snow {
        list.push(32);
    } else if py16 < w.world_surface
        && (p.player.x < 4000.0 || p.player.x > (16 * (w.width - 250)) as f32)
    {
        list.push(29);
    } else if p.player.zone_desert {
        list.push(28);
    } else {
        list.push(23);
    }
}

/// `ProbeCritters` (`EmoteBubble.cs:481-536`).
fn probe_critters(
    list: &mut Vec<i32>,
    p: &NpcEmoteProbe,
    anchor: &crate::npc::Npc,
    rng: &mut tr_core::UnifiedRandom,
) {
    let w = p.world;
    let (_, cy) = anchor.center();
    let mut num = 1.0f32;
    let mut num2 = 1.0f32;
    if (cy as f64) < w.rock_layer * 16.0 {
        num2 = 0.2;
    } else {
        num = 0.2;
    }
    if rng.next_float() <= num {
        if w.day_time {
            list.extend_from_slice(&[13, 12, 68, 62, 63, 69, 70]);
        }
        if !w.day_time || (w.day_time && (w.time < 5400.0 || w.time > 48600.0)) {
            list.push(61);
        }
        if w.downed_goblins {
            list.push(64);
        }
        if w.downed_frost {
            list.push(66);
        }
        if w.downed_pirates {
            list.push(65);
        }
        if w.downed_martians {
            list.push(71);
        }
        if w.crimson {
            list.push(67);
        }
    }
    if rng.next_float() <= num2 {
        list.push(72);
        list.push(69);
    }
}

/// `ProbeItems` (`EmoteBubble.cs:396-408`).
fn probe_items(list: &mut Vec<i32>, p: &NpcEmoteProbe) {
    list.extend_from_slice(&[7, 73, 74, 75, 78, 90]);
    if p.player.hp < p.player.stat_life_max2 / 2 {
        list.push(84);
    }
}

/// `ProbeBosses` (`EmoteBubble.cs:564-702`): the `||` short-circuits keep the
/// exact `Main.rand.Next` draw order.
fn probe_bosses(list: &mut Vec<i32>, p: &NpcEmoteProbe, rng: &mut tr_core::UnifiedRandom) {
    let w = p.world;
    let mut num = 0;
    if (!w.downed_eoc && !w.day_time) || w.downed_eoc {
        num = 1;
    }
    if w.downed_eow {
        num = 2;
    }
    if w.downed_queen_bee || w.downed_skeletron {
        num = 3;
    }
    if w.hard_mode {
        num = 4;
    }
    if w.downed_mech_boss_any {
        num = 5;
    }
    if w.downed_plant_boss {
        num = 6;
    }
    if w.downed_golem {
        num = 7;
    }
    if w.downed_ancient_cultist {
        num = 8;
    }
    let mut max_value = 10;
    if w.downed_moon_lord {
        max_value = 1;
    }
    if (num >= 1 && num <= 2) || (num >= 1 && rng.next_max(max_value) == 0) {
        list.push(39);
        if w.crimson {
            list.push(41);
        } else {
            list.push(40);
        }
        list.push(51);
    }
    if (num >= 2 && num <= 3) || (num >= 2 && rng.next_max(max_value) == 0) {
        list.push(43);
        list.push(42);
    }
    if (num >= 4 && num <= 5) || (num >= 4 && rng.next_max(max_value) == 0) {
        list.push(44);
        list.push(47);
        list.push(45);
        list.push(46);
    }
    if (num >= 5 && num <= 6) || (num >= 5 && rng.next_max(max_value) == 0) {
        if !w.downed_mech_boss1 {
            list.push(47);
        }
        if !w.downed_mech_boss2 {
            list.push(45);
        }
        if !w.downed_mech_boss3 {
            list.push(46);
        }
        list.push(48);
    }
    if num == 6 || (num >= 6 && rng.next_max(max_value) == 0) {
        list.push(48);
        list.push(49);
        list.push(50);
    }
    if num == 7 || (num >= 7 && rng.next_max(max_value) == 0) {
        list.push(49);
        list.push(50);
        list.push(52);
    }
    if num == 8 || (num >= 8 && rng.next_max(max_value) == 0) {
        list.push(52);
        list.push(53);
    }
    // A08-0066 / `EmoteBubble.cs:662-665`: `NPC.downedPirates &&
    // Main.expertMode` (`Main.cs:2899`: `Difficulty >= Expert`, which
    // includes the For-the-Worthy +1 and the Journey slider override).
    if w.downed_pirates && p.expert_mode {
        list.push(59);
    }
    if w.downed_martians {
        list.push(60);
    }
    if w.downed_christmas_ice_queen {
        list.push(57);
    }
    if w.downed_christmas_santank {
        list.push(58);
    }
    if w.downed_christmas_tree {
        list.push(56);
    }
    if w.downed_halloween_king {
        list.push(55);
    }
    if w.downed_halloween_tree {
        list.push(54);
    }
    if w.downed_empress_of_light {
        list.push(143);
    }
    if w.downed_queen_slime {
        list.push(144);
    }
    if w.downed_deerclops {
        list.push(150);
    }
}

/// `ProbeDebuffs` (`EmoteBubble.cs:376-394`): NPC fire/poison are buffs 24/20.
fn probe_debuffs(
    list: &mut Vec<i32>,
    p: &NpcEmoteProbe,
    anchor: &crate::npc::Npc,
    rng: &mut tr_core::UnifiedRandom,
) {
    let w = p.world;
    let center_y = p.player.center_y;
    if center_y > (w.height as f32 * 16.0 - 3200.0)
        || p.player.on_fire
        || anchor.buffs.has_buff(24)
        || p.player.on_fire2
    {
        list.push(9);
    }
    if rng.next_max(2) == 0 {
        list.push(11);
    }
    if p.player.poisoned || anchor.buffs.has_buff(20) || p.player.zone_jungle {
        list.push(8);
    }
    if p.player.held_item_kind == 215 || rng.next_max(3) == 0 {
        list.push(10);
    }
}

/// `ProbeEvents` (`EmoteBubble.cs:344-374`).
fn probe_events(list: &mut Vec<i32>, p: &NpcEmoteProbe, rng: &mut tr_core::UnifiedRandom) {
    let w = p.world;
    if p.party_is_up && rng.next_max(3) == 0 {
        let choices = [127, 128, 129, 126];
        list.push(choices[rng.next_max(4) as usize]);
    }
    if w.blood_moon || (!w.day_time && rng.next_max(4) == 0) {
        list.push(18);
    }
    if w.eclipse || (w.hard_mode && rng.next_max(4) == 0) {
        list.push(19);
    }
    if (!w.day_time || w.spawn_meteor) && w.downed_eow {
        list.push(99);
    }
    if w.pumpkin_moon
        || ((w.downed_halloween_king || w.downed_halloween_tree) && !w.day_time)
    {
        list.push(20);
    }
    if w.snow_moon
        || ((w.downed_christmas_ice_queen
            || w.downed_christmas_santank
            || w.downed_christmas_tree)
            && !w.day_time)
    {
        list.push(21);
    }
    if w.dd2_event_ongoing || w.dd2_downed_t1 || w.dd2_downed_t2 || w.dd2_downed_t3 {
        list.push(133);
    }
}

/// `ProbeWeather` (`EmoteBubble.cs:312-342`).
fn probe_weather(list: &mut Vec<i32>, p: &NpcEmoteProbe) {
    let w = p.world;
    if p.cloud_bg_active > 0.0 {
        list.push(96);
    }
    if w.cloud_alpha > 0.0 {
        if !w.day_time {
            list.push(5);
        }
        list.push(4);
        if p.player.zone_snow {
            list.push(98);
        }
        if p.player.x < 4000.0
            || (p.player.x > (w.width * 16 - 4000) as f32
                && (p.player.y as f64) < w.world_surface / 16.0)
        {
            list.push(97);
        }
    } else {
        list.push(95);
    }
    if p.player.zone_hallow {
        list.push(6);
    }
}

/// `ProbeExceptions` (`EmoteBubble.cs:704-1009`).
fn probe_exceptions(
    list: &mut Vec<i32>,
    p: &NpcEmoteProbe,
    anchor: &crate::npc::Npc,
    other: Option<&crate::npc::Npc>,
) {
    let w = p.world;
    let ty = anchor.kind.cs_id() as i32;
    let other_ty = other.map(|n| n.kind.cs_id() as i32);
    match ty {
        17 => list.extend_from_slice(&[80, 85, 85, 85, 85]),
        18 => list.extend_from_slice(&[73, 73, 84, 75]),
        19 => {
            if other_ty == Some(22) {
                list.extend_from_slice(&[1, 1, 93, 92]);
            } else {
                list.extend_from_slice(&[82, 82, 85, 85, 77, 93]);
            }
        }
        20 => {
            if list.contains(&121) {
                list.push(121);
                list.push(121);
            }
            list.push(14);
            list.push(14);
        }
        22 => {
            if !w.blood_moon {
                if other_ty == Some(19) {
                    list.extend_from_slice(&[1, 1, 93, 92]);
                } else {
                    list.push(79);
                }
            }
            if !w.day_time {
                list.push(16);
                list.push(16);
                list.push(16);
            }
        }
        37 => list.extend_from_slice(&[43, 43, 43, 72, 72]),
        38 => {
            if w.blood_moon {
                list.extend_from_slice(&[77, 77, 77, 81]);
            } else {
                list.extend_from_slice(&[77, 77, 81, 81, 81, 90, 90]);
            }
        }
        54 => {
            if w.blood_moon {
                list.extend_from_slice(&[43, 72, 1]);
            } else {
                if list.contains(&111) {
                    list.push(111);
                }
                list.push(17);
            }
        }
        107 => {
            if other_ty == Some(124) {
                if let Some(i) = list.iter().position(|&e| e == 111) {
                    list.remove(i);
                }
                list.extend_from_slice(&[0, 0, 0, 17, 17, 86, 88, 88]);
            } else {
                if list.contains(&111) {
                    list.push(111);
                    list.push(111);
                    list.push(111);
                }
                list.extend_from_slice(&[91, 92, 91, 92]);
            }
        }
        108 => list.extend_from_slice(&[100, 89, 11]),
        124 => {
            if other_ty == Some(107) {
                if let Some(i) = list.iter().position(|&e| e == 111) {
                    list.remove(i);
                }
                list.extend_from_slice(&[0, 0, 0, 17, 17, 88, 88]);
                return;
            }
            if list.contains(&109) {
                list.push(109);
                list.push(109);
                list.push(109);
            }
            if list.contains(&108) {
                if let Some(i) = list.iter().position(|&e| e == 108) {
                    list.remove(i);
                }
                if w.hard_mode {
                    list.push(108);
                    list.push(108);
                } else {
                    list.push(106);
                    list.push(106);
                }
            }
            list.push(43);
            list.push(2);
        }
        142 => list.extend_from_slice(&[32, 66, 17, 15, 15]),
        160 => list.extend_from_slice(&[10, 89, 94, 8]),
        178 => list.extend_from_slice(&[83, 83]),
        207 => list.extend_from_slice(&[28, 95, 93]),
        208 => list.extend_from_slice(&[94, 17, 3, 77]),
        209 => list.extend_from_slice(&[48, 83, 5, 5]),
        227 => list.extend_from_slice(&[63, 68]),
        228 => list.extend_from_slice(&[24, 24, 95, 8]),
        229 => list.extend_from_slice(&[93, 9, 65, 120, 59]),
        353 => {
            if list.contains(&104) {
                list.push(104);
                list.push(104);
            }
            if list.contains(&111) {
                list.push(111);
                list.push(111);
            }
            list.push(67);
        }
        368 => list.extend_from_slice(&[85, 7, 79]),
        369 => {
            if !w.blood_moon {
                list.extend_from_slice(&[70, 70, 76, 76, 79, 79]);
                if (anchor.y as f64) < w.world_surface {
                    list.push(29);
                }
            }
        }
        453 => list.extend_from_slice(&[72, 69, 87, 3]),
        441 => list.extend_from_slice(&[100, 100, 1, 1, 1, 87]),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bubble_lifecycle_pops_and_expires() {
        let mut sys = EmoteSystem::default();
        sys.new_bubble(0);
        assert_eq!(sys.bubbles.len(), 1);
        // The second bubble fades the first (`OnBubbleChange`).
        sys.new_bubble(4);
        assert_eq!(sys.bubbles.len(), 2);
        assert_eq!(sys.bubbles[0].life_time, 6);
        // The first pops out after 6 ticks.
        for _ in 0..6 {
            sys.update_all();
        }
        assert_eq!(sys.bubbles.len(), 1);
        assert_eq!(sys.bubbles[0].emote, 4);
        // The frame flips every 8 ticks over 2 frames.
        for _ in 0..8 {
            sys.update_all();
        }
        assert_eq!(sys.bubbles[0].frame, 1);
        // The 360-tick lifetime expires.
        for _ in 0..400 {
            sys.update_all();
        }
        assert!(sys.bubbles.is_empty());
    }

    #[test]
    fn the_bubble_lives_exactly_360_ticks() {
        // `MakeLocalPlayerEmote`'s `NewBubble(emoteId, anchor, 360)`
        // (`EmoteBubble.cs:229`) + `Update`'s `--lifeTime` (`:141`) and
        // `UpdateAll`'s `lifeTime <= 0` cleanup (`:51`): the bubble is
        // still alive after 359 ticks and gone on the 360th — not before.
        let mut sys = EmoteSystem::default();
        sys.new_bubble(0);
        for _ in 0..359 {
            sys.update_all();
        }
        assert_eq!(sys.bubbles.len(), 1, "359 ticks: still alive");
        assert_eq!(sys.bubbles[0].life_time, 1);
        sys.update_all();
        assert!(sys.bubbles.is_empty(), "the 360th tick expires it");
    }

    #[test]
    fn the_frame_advance_stops_at_expiry_and_flips_every_8_ticks() {
        // `Update` (`EmoteBubble.cs:139-149`): `--lifeTime > 0 &&
        // ++frameCounter >= 8` — the frame counter short-circuits once the
        // lifetime is spent, and the frame wraps 0 → 1 → 0.
        let mut sys = EmoteSystem::default();
        sys.new_bubble(0);
        for tick in 1..=16 {
            sys.update_all();
            let b = &sys.bubbles[0];
            assert_eq!(b.frame, (tick / 8) % 2, "tick {tick}");
        }
        // Fade the bubble to its last tick and pin the frozen counter.
        sys.bubbles[0].life_time = 1;
        sys.bubbles[0].frame_counter = 3;
        sys.update_all();
        assert!(sys.bubbles.is_empty());
    }

    #[test]
    fn the_second_bubble_pops_the_first_even_mid_pop() {
        // `OnBubbleChange` (`EmoteBubble.cs:207-221`): every other bubble
        // on the same player gets `lifeTime = 6` unconditionally (`:218`)
        // — including one already inside its closing pop.
        let mut sys = EmoteSystem::default();
        sys.new_bubble(0);
        sys.bubbles[0].life_time = 3; // already popping out
        sys.new_bubble(4);
        assert_eq!(sys.bubbles[0].life_time, 6, "reset to the full pop");
        assert_eq!(sys.bubbles[1].life_time, 360, "the new one untouched");
    }

    #[test]
    fn the_button_blink_is_a_20_tick_cycle_not_the_hover() {
        // `EmoteButton.UpdateFrame` (`:38-44`) + `GetFrame` (`:32-36`):
        // `++_frameCounter >= 20` wraps; frame 1 while `>= 10`. The wheel's
        // buttons share the counter (the page rebuild starts them all at 0).
        // A08-0238: the tick belongs to `EmoteButton.Update` (UI update),
        // not to `EmoteBubble.UpdateAll`, so drive `update_buttons`.
        let mut sys = EmoteSystem::default();
        sys.open();
        assert_eq!(sys.button_frame(), 0);
        for _ in 0..10 {
            sys.update_buttons();
        }
        assert_eq!(sys.button_frame(), 1);
        for _ in 0..10 {
            sys.update_buttons();
        }
        assert_eq!(sys.button_tick, 0);
        assert_eq!(sys.button_frame(), 0);
        // Each open rebuilds the page (`UIEmotesMenu.OnActivate` `:30-44`).
        for _ in 0..12 {
            sys.update_buttons();
        }
        sys.open();
        assert_eq!(sys.button_frame(), 0);
    }

    /// A08-0238 — `EmoteButton.Update` (`EmoteButton.cs:38-50`) runs from the
    /// UI update (`Main.UpdateUIStates` `Main.cs:17314`), independent of
    /// `EmoteBubble.UpdateAll` (`:17415-17418`, gated by `!gamePaused`).
    #[test]
    fn a08_0238_button_tick_is_independent_of_bubble_update() {
        let mut sys = EmoteSystem::default();
        // Closed wheel: no buttons exist, `update_buttons` leaves the counter.
        sys.update_buttons();
        assert_eq!(sys.button_tick, 0);
        sys.open();
        // World-step bubble updates never move the button counter any more.
        for _ in 0..25 {
            sys.update_all();
        }
        assert_eq!(sys.button_tick, 0, "update_all no longer ticks buttons");
        // UI updates move it (10 -> frame 1, 20 -> wraps to 0).
        for _ in 0..10 {
            sys.update_buttons();
        }
        assert_eq!(sys.button_frame(), 1);
        for _ in 0..10 {
            sys.update_buttons();
        }
        assert_eq!(sys.button_tick, 0);
    }

    #[test]
    fn the_resolver_takes_ids_and_names() {
        // The row lookup reads the process-global language manager, which a
        // nextest process starts empty; load English under the shared lock
        // (the `lang.rs` test convention).
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(resolve("4"), Some(4));
        assert_eq!(resolve("150"), Some(150));
        assert_eq!(resolve("151"), None);
        // `EmojiCommand.cs:25-30` keys `_byName` on `Lang.GetEmojiName(i)` and
        // `LocalizedText.cs:176-184` `EqualsCommand` lower-cases the INPUT and
        // compares the row's `Value` verbatim — not the raw `EmotionLove`
        // const name (that is the alias key).
        let love = crate::lang::text("EmojiName.EmotionLove");
        assert_eq!(resolve(&love), Some(0));
        assert_eq!(resolve(&love.to_ascii_uppercase()), Some(0));
        assert_eq!(resolve("EmotionLove"), None, "the const name is not the display text");
        assert_eq!(resolve("nope"), None);
        // `lang::text` answers a missing row's key as its own placeholder;
        // `EmojiCommand.cs:25-29` excludes `LocalizedText.Empty`, and the
        // case-sensitive comparison rejects the key form either way.
        assert_eq!(resolve("EmojiName.EmotionLove"), None);
        assert_eq!(resolve("emojiname.emotionlove"), None);
    }

    /// A08-0239 — `int.TryParse(message.Text, out result)`
    /// (`EmojiCommand.cs:54`) uses `NumberStyles.Integer`, which trims only
    /// the ASCII whitespace U+0009..U+000D and U+0020; a Unicode-space-padded
    /// number (NBSP U+00A0, ideographic U+3000) fails TryParse and then the
    /// name table, so C# resolves nothing.
    #[test]
    fn a08_0239_resolve_numeric_trims_only_ascii_integer_whitespace() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(resolve("4"), Some(4));
        assert_eq!(resolve(" 4 "), Some(4));
        assert_eq!(resolve("\t\r\n\x0b\x0c4"), Some(4), "U+0009..U+000D allowed");
        assert_eq!(resolve("+4"), Some(4), "optional sign");
        assert_eq!(resolve("4\u{00A0}"), None, "NBSP is not NumberStyles.Integer white");
        assert_eq!(resolve("\u{00A0}4"), None);
        assert_eq!(resolve("\u{3000}4"), None, "ideographic space rejected");
        assert_eq!(resolve("\u{2003}4"), None, "em space rejected");
        // The name branch still compares the untrimmed argument.
        let love = crate::lang::text("EmojiName.EmotionLove");
        assert_eq!(resolve(&love), Some(0));
        assert_eq!(resolve(&format!(" {love} ")), None);
    }

    #[test]
    fn c0621_ru_locale_matches_the_localized_value_not_a_lowercased_copy() {
        // `LocalizedText.EqualsCommand` (`LocalizedText.cs:176-184`) compares
        // `text.ToLower()` against the localized `Value` verbatim; in ru-RU
        // `EmojiName.EmotionLove` is "сердце", so the localized name resolves
        // while the active-culture row is what `_byName` carries.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        crate::lang::set_language(tr_core::localization::GameCulture::Russian);
        let love = crate::lang::text("EmojiName.EmotionLove");
        let present = crate::lang::exists("EmojiName.EmotionLove");
        assert!(present, "ru-RU carries EmojiName.EmotionLove");
        // `_byName` is keyed on the active-culture `LocalizedText` objects
        // (`EmojiCommand.cs:25-30`), so `EqualsCommand` matches the ru-RU
        // `Value` while ru-RU is the active culture (`LocalizedText.cs:176-184`).
        assert_eq!(resolve(&love), Some(0), "the localized Value matches");
        assert_eq!(
            resolve(&love.to_uppercase()),
            Some(0),
            "the argument is lower-cased (C# `text.ToLower()`), not the stored Value"
        );
        crate::lang::set_language(tr_core::localization::GameCulture::English);
    }

    // S1-E-26 wave B — the bubble frame-selection math, verified against
    // `EmoteBubble.Draw` (`EmoteBubble.cs:161-186`) line by line. Tests
    // written, not run (code-only mode).

    #[test]
    fn the_pop_gate_is_the_first_and_last_6_ticks() {
        // `EmoteBubble.cs:167`: `lifeTime < 6 || lifeTimeStart - lifeTime < 6`.
        let mut sys = EmoteSystem::default();
        sys.new_bubble(0); // lifeTime = lifeTimeStart = 360 (`:229`).
        let b = &sys.bubbles[0];
        assert!(b.popping(), "age 0 < 6: the opening pop");
        assert_eq!(b.shell_column(), 0, "`:168`'s flag arm draws column 0");
        // Age 5 is still popping; age 6 is the first open tick.
        let mut open = sys.bubbles[0].clone();
        open.life_time = 355; // age 5
        assert!(open.popping());
        open.life_time = 354; // age 6
        assert!(!open.popping());
        assert_eq!(open.shell_column(), 1, "the open shell is column 1");
        // The closing pop: lifeTime 6..1 pops, 0 is already cleaned up
        // (`UpdateAll` `:51`).
        for lt in (1..=5).rev() {
            open.life_time = lt;
            assert!(open.popping(), "lifeTime {lt} < 6");
            assert_eq!(open.shell_column(), 0);
        }
        open.life_time = 6;
        assert!(!open.popping(), "lifeTime 6 is the last open tick");
        assert_eq!(open.shell_column(), 1);
    }

    #[test]
    fn the_pop_gate_runs_through_the_lifetime() {
        // Drive the real update: the gate flips at age 6 and back at
        // lifeTime 5, exactly once each over the 360-tick life.
        let mut sys = EmoteSystem::default();
        sys.new_bubble(3);
        let mut open_ticks = 0;
        for _ in 0..360 {
            if let Some(b) = sys.bubbles.first() {
                if !b.popping() {
                    open_ticks += 1;
                }
            }
            sys.update_all();
        }
        // 360 ticks − 6 opening − 5 closing (lifeTime 5..1) = 349 open.
        assert_eq!(open_ticks, 349);
    }

    #[test]
    fn the_emote_frame_is_the_c_sharp_cell_formula() {
        // `EmoteBubble.cs:184`: column `emote*2%8 + frame`, row
        // `1 + emote/4`. Emote 0 → cols 0/1 row 1; emote 3 → cols 6/7
        // row 1; emote 4 wraps to cols 0/1 row 2; emote 87 → col 6 row 22;
        // emote 150 (the last, `EmoteID.cs:311`) → col 4 row 38.
        let mut sys = EmoteSystem::default();
        sys.new_bubble(0);
        let mut b = sys.bubbles[0].clone();
        assert_eq!(b.emote_frame(), (0, 1));
        b.frame = 1;
        assert_eq!(b.emote_frame(), (1, 1));
        b.emote = 3;
        b.frame = 0;
        assert_eq!(b.emote_frame(), (6, 1));
        b.emote = 4;
        assert_eq!(b.emote_frame(), (0, 2));
        b.emote = 87;
        assert_eq!(b.emote_frame(), (6, 22));
        b.emote = 150;
        assert_eq!(b.emote_frame(), (4, 38));
        // The last row fits the sheet: SHEET_ROWS = 2 + (151-1)/4 = 39
        // (`EmoteBubble.cs:39`), rows 1..38 hold the emotes.
        assert_eq!(SHEET_ROWS, 39);
        assert!(b.emote_frame().1 < SHEET_ROWS);
    }

    #[test]
    fn only_87_and_89_unflip_when_facing_right() {
        // `EmoteBubble.cs:179-183`: `(emote == 87 || emote == 89) &&
        // FlipHorizontally` — every other emote keeps the anchor's flip.
        assert!(bubble_unflips(87, true));
        assert!(bubble_unflips(89, true));
        assert!(!bubble_unflips(87, false), "no flip to clear");
        assert!(!bubble_unflips(88, true), "the kiss emote flips normally");
        assert!(!bubble_unflips(0, true));
        assert!(!bubble_unflips(150, true));
    }

    #[test]
    fn the_sheet_geometry_matches_the_frame_division() {
        // `Utils.Frame` is integer division: Extra_48 is 272x1092, so
        // 272/8 = 34 wide and 1092/39 = 28 tall — the frame size the
        // `EmoteButton` ctor reads (`EmoteButton.cs:27-29`).
        let (sheet_w, sheet_h) = (272u32, 1092u32);
        assert_eq!(sheet_w / 8, 34);
        assert_eq!(sheet_h / SHEET_ROWS as u32, 28);
        // `EMOTE_SHEET_EMOTES_PER_ROW = 4` (`EmoteBubble.cs:37`): four
        // emotes per row, two columns each — 8 columns total (`:35`).
        assert_eq!(4 * 2, 8);
    }

    // — W4-f39 closeout witness (written-not-run, code-only lane): the
    // seasonal boss-emote gate table (`UIEmotesMenu.cs:250-269`) reads
    // the five Phase-B downed flags. The wheel wiring itself is the
    // W4-g54 co-lane hand-off (see `seasonal_boss_emote_gates`). —

    #[test]
    fn w4_f39_the_seasonal_emotes_follow_the_five_downed_flags() {
        let mut w = tr_core::World::new("t".into(), 8, 8);
        // A fresh world: all five gated out.
        assert_eq!(
            seasonal_boss_emote_gates(&w),
            [(54, false), (55, false), (56, false), (57, false), (58, false)]
        );
        // Each flag opens exactly its emote (the C# ifs are independent).
        w.downed_halloween_tree = true;
        assert_eq!(seasonal_boss_emote_gates(&w)[0], (54, true));
        assert_eq!(seasonal_boss_emote_gates(&w)[1], (55, false));
        w.downed_halloween_king = true;
        w.downed_christmas_tree = true;
        w.downed_christmas_ice_queen = true;
        w.downed_christmas_santank = true;
        assert_eq!(
            seasonal_boss_emote_gates(&w),
            [(54, true), (55, true), (56, true), (57, true), (58, true)]
        );
        // The ids match the roster names (the EmoteID const table).
        for (id, _) in seasonal_boss_emote_gates(&w) {
            let name = EMOTE_NAMES.iter().find(|(i, _)| *i == id).unwrap().1;
            assert!(name.starts_with("Boss"), "{id} is a boss emote");
        }
    }

    #[test]
    fn w4_f39_the_seasonal_help_text_gates_match_the_source() {
        // `Main.cs:40819`/`:40824`: hardMode + downedGolem + NONE of the
        // season's bosses downed → the hint; any downed flag closes it.
        let mut w = tr_core::World::new("t".into(), 8, 8);
        assert_eq!(seasonal_help_text_gate(&w, 1155), None, "pre-hardmode");
        w.hard_mode = true;
        assert_eq!(seasonal_help_text_gate(&w, 1155), None, "pre-golem");
        w.downed_golem = true;
        assert_eq!(
            seasonal_help_text_gate(&w, 1155),
            Some("GuideHelpTextSpecific.Help_1155")
        );
        assert_eq!(
            seasonal_help_text_gate(&w, 1156),
            Some("GuideHelpTextSpecific.Help_1156")
        );
        // One halloween boss downed closes 1155 but not 1156.
        w.downed_halloween_king = true;
        assert_eq!(seasonal_help_text_gate(&w, 1155), None);
        assert_eq!(
            seasonal_help_text_gate(&w, 1156),
            Some("GuideHelpTextSpecific.Help_1156")
        );
        // The tree alone closes it too (both flags gate).
        w.downed_halloween_king = false;
        w.downed_halloween_tree = true;
        assert_eq!(seasonal_help_text_gate(&w, 1155), None);
        // Each christmas flag closes 1156 independently.
        w.downed_christmas_santank = true;
        assert_eq!(seasonal_help_text_gate(&w, 1156), None);
        w.downed_christmas_santank = false;
        w.downed_christmas_ice_queen = true;
        assert_eq!(seasonal_help_text_gate(&w, 1156), None);
        // Other help ids never answer.
        w.downed_christmas_ice_queen = false;
        assert_eq!(seasonal_help_text_gate(&w, 1154), None);
        assert_eq!(seasonal_help_text_gate(&w, 1157), None);
    }

    #[test]
    fn a_client_does_not_create_local_bubbles_or_consume_ids() {
        // `EmoteBubble.NewBubble` (`EmoteBubble.cs:82-85`): netMode 1 returns
        // -1 before `AssignNewID`, so the local map and NextID stay put.
        let mut sys = EmoteSystem::default();
        sys.net_mode = 1;
        sys.new_bubble(0);
        assert!(sys.new_bubble_on(4, 1, 0, 0).is_none());
        assert!(sys.bubbles.is_empty());
        // Back in single-player the first id is still 0.
        sys.net_mode = 0;
        assert_eq!(sys.new_bubble_on(4, 1, 0, 0), Some(0));
        assert_eq!(sys.bubbles.len(), 1);
    }

    #[test]
    fn a08_0012_host_queues_91_for_new_bubbles() {
        // `EmoteBubble.cs:89-92` / `:107-110`: at `netMode == 2` both
        // `NewBubble` and `NewBubbleNPC` send `91`; single-player and clients
        // queue nothing.
        let mut sys = EmoteSystem::default();
        sys.net_mode = 0;
        assert_eq!(sys.new_bubble_on(4, 1, 0, 0), Some(0));
        sys.new_bubble_npc(3, 7, 60);
        assert!(sys.emote_outbox.is_empty(), "single-player sends no 91");

        sys.net_mode = 2;
        assert_eq!(sys.new_bubble_on(17, 1, 3, 0), Some(2));
        sys.new_bubble_npc(3, 7, 60);
        assert_eq!(sys.emote_outbox, vec![2, 3], "host queues both ids");

        sys.net_mode = 1;
        assert!(sys.new_bubble_on(5, 1, 0, 0).is_none());
        sys.new_bubble_npc(5, 1, 60);
        assert_eq!(sys.emote_outbox, vec![2, 3], "client queues nothing");
    }

    #[test]
    fn packet_91_negative_ids_never_alias_bubble_zero() {
        // `MessageBuffer.cs:3486-3495`/`:3519-3531`: the C# `byID` keys the raw
        // signed int, so id -1 neither removes nor overwrites bubble 0.
        let mut sys = EmoteSystem::default();
        sys.new_bubble(0);
        assert_eq!(sys.bubbles[0].id, 0);
        sys.remove_net(-1);
        assert_eq!(sys.bubbles.len(), 1, "Remove(-1) is a no-op");
        let bogus = crate::net::EmoteBubble {
            id: -1,
            anchor_kind: 1,
            anchor_index: 0,
            life_time: 120,
            emote: 9,
            metadata: 0,
        };
        sys.upsert_net(&bogus, 0);
        assert_eq!(sys.bubbles.len(), 1);
        assert_eq!(sys.bubbles[0].emote, 0, "bubble 0 keeps its emote");
        assert_eq!(sys.bubbles[0].life_time, 360);
    }

    #[test]
    fn c5442_resolve_falls_back_to_the_english_value() {
        // `LocalizedText.EqualsCommand` (`LocalizedText.cs:176-184`): in ru-RU
        // `EmojiName.EmotionLove` is "сердце" and its EnglishValue is "heart",
        // so `/emoji heart` resolves while the localized row is active.
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        crate::lang::set_language(tr_core::localization::GameCulture::Russian);
        assert_ne!(crate::lang::text("EmojiName.EmotionLove"), "heart");
        assert_eq!(resolve("heart"), Some(0), "EnglishValue fallback");
        assert_eq!(resolve("HEART"), Some(0), "argument lower-cased");
        assert_eq!(resolve("сердце"), Some(0), "localized Value");
        crate::lang::set_language(tr_core::localization::GameCulture::English);
    }

    #[test]
    fn a08_0066_probe_bosses_pirate_emote_requires_expert_mode() {
        // `EmoteBubble.cs:662-665`: `NPC.downedPirates && Main.expertMode`
        // (not `game_mode >= 1`: FTW adds +1 to Difficulty, Journey reads
        // the slider override).
        let mut w = tr_core::World::new("t".into(), 10, 10);
        w.downed_pirates = true;
        let npcs: [crate::npc::Npc; 0] = [];
        let mut probe = NpcEmoteProbe {
            world: &w,
            player: NpcEmotePlayer::default(),
            npcs: &npcs[..],
            party_is_up: false,
            cloud_bg_active: 0.0,
            expert_mode: false,
        };
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut list = Vec::new();
        probe_bosses(&mut list, &probe, &mut rng);
        assert!(!list.contains(&59), "non-expert: no pirate-ship emote");
        probe.expert_mode = true;
        let mut rng = tr_core::UnifiedRandom::new(0);
        let mut list = Vec::new();
        probe_bosses(&mut list, &probe, &mut rng);
        assert!(list.contains(&59), "expert: pirate-ship emote joins the list");
    }

    #[test]
    fn a08_0065_nearest_emote_player_matches_find_closest() {
        // `Player.cs:4937-4962`: first active slot fallback, then the
        // nearest `active && !dead` player by Manhattan centre distance
        // (ascending slot order wins ties).
        let w = tr_core::World::new("t".into(), 10, 10);
        let mut local = crate::player::Player::spawn(&w);
        local.x = 0.0;
        local.y = 0.0;
        local.dead = false;
        let mut scene = tr_core::scene::SceneMetrics::new();
        scene.zone_snow = true;
        let mut peer = crate::net::PlayerNet::default();
        peer.id = 5;
        peer.x = 900.0;
        peer.y = 900.0;
        peer.hp = 100;
        peer.stat_life_max2 = 100;
        peer.dead = false;
        peer.zone.zone1.set(2, true); // ZoneHallow
        peer.buffs.push(20); // poisoned
        let mut remotes = std::collections::HashMap::new();
        remotes.insert(5u32, peer);

        // Anchor next to the peer: the peer is the FindClosest winner and
        // its synced flags feed the probes.
        let view = nearest_npc_emote_player(&local, &scene, &remotes, 0, (910.0, 921.0));
        assert_eq!(view.x, 900.0, "peer position");
        assert!(view.zone_hallow, "peer zone1[2] = ZoneHallow");
        assert!(view.poisoned, "peer buff 20 = poisoned");

        // Anchor next to the local player: the session player wins and
        // carries the live SceneMetrics zones.
        let view = nearest_npc_emote_player(&local, &scene, &remotes, 0, (10.0, 21.0));
        assert_eq!(view.x, 0.0);
        assert!(view.zone_snow);
        assert!(!view.zone_hallow);

        // A dead peer is skipped by the scan (the active local player wins
        // even next to the dead peer).
        remotes.get_mut(&5).unwrap().dead = true;
        let view = nearest_npc_emote_player(&local, &scene, &remotes, 0, (910.0, 921.0));
        assert_eq!(view.x, 0.0);
    }
}
