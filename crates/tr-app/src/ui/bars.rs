//! The boss health bar: the `BigProgressBarSystem` / `BigProgressBarHelper`
//! port — the six 516x58 rows of the `UI_BossBar` sheet around a 456x22 bar at
//! the bottom centre of the screen, the selected boss's head icon and the
//! `current / max` text in `Fonts/Item_Stack`.
//!
//! `select_boss` reproduces `BigProgressBarSystem.TryFindingNPCToTrack` /
//! `TryTracking` (`BigProgressBarSystem.cs:102-119`, `:121-149`): the nearest
//! active, on-screen (+5000 px inflated rect) NPC whose bar validates. The bar
//! class comes from `_bossBarsByNpcNetId` (`:44-72`), so the Eater of Worlds,
//! Brain of Cthulhu, Twins, Golem, Moon Lord, Lunar Pillars, Pirate Ship,
//! Martian Saucer and Deerclops aggregate their parts exactly like their
//! `*BigProgressBar.cs` implementations; every other boss with a
//! `NPCID.Sets.BossHeadTextures` row (`NPCID.cs:4867`) uses
//! `CommonBossBigProgressBar` (`CommonBossBigProgressBar.cs:12-31`) and its
//! own head sheet. `NeverValidProgressBar` types (Dungeon Guardian, DD2
//! portal/crystal, the cultist clone, the free Golem head) never track.
//!
//! `draw_fancy_bar` is the 4-arg `DrawFancyBar` (`BigProgressBarHelper.cs:26-60`)
//! plus the shielded 7-arg overload (`:78-134`) for the Lunar Pillars. The
//! head index and shield pair ride a thread-local because the `ui::draw_hud`
//! seam only carries `(hp, max_hp)`; `draw.rs` fills it through
//! `set_selected` immediately before the HUD draws.

use std::cell::{Cell, RefCell};

use glam::Vec2;
use tr_render::SpriteRenderer;

use super::color;
use super::text::{draw_border_string, hud_item_text_width, BorderFont};
use crate::assets;
use crate::npc::{Npc, NpcKind};

/// The four `Utils.DrawBorderStringFourWay` border-pass offsets, in order
/// (`Utils.cs:2629-2648`): left, right, up, down — each ±2 px around the draw
/// point. The centre colour pass is the shared `text::draw_border_string`'s
/// own (`Utils.cs:2649-2653`).
const FOUR_WAY_RING: [[f32; 2]; 4] = [
    [-2.0, 0.0],
    [2.0, 0.0],
    [0.0, -2.0],
    [0.0, 2.0],
];

/// `Color.White` — the centre text pass (`Utils.cs:2649-2653`) and the white
/// sprite tints (`BigProgressBarHelper.cs:49-55`).
const TEXT_COLOR: [f32; 4] = [1.0, 1.0, 1.0, 1.0];

/// King Slime's head (`BossHeadTextures[50]`, `NPCID.cs:4867`) — the
/// pre-selection fallback, so a direct `draw_fancy_bar` call keeps the old
/// `NPC_Head_Boss_7` icon.
pub const DEFAULT_HEAD_INDEX: i32 = 7;

/// The fixed head indices the special bars draw instead of the aimed NPC's
/// state-dependent one.
const HEAD_EATER_OF_WORLDS: i32 = 2; // `BossHeadTextures[13]` (`EaterOfWorldsProgressBar.cs:50`)
const HEAD_BRAIN: i32 = 23; // `BossHeadTextures[266]` (`BrainOfCthuluBigProgressBar.cs:49`)
const HEAD_GOLEM: i32 = 5; // `BossHeadTextures[246]` (`GolemHeadProgressBar.cs:52`)
const HEAD_MOON_LORD: i32 = 8; // `BossHeadTextures[396]` (`MoonLordProgressBar.cs:73`)
const HEAD_PIRATE_SHIP: i32 = 26; // `BossHeadTextures[491]` (`PirateShipBigProgressBar.cs:58`)
const HEAD_MARTIAN_SAUCER: i32 = 9; // `BossHeadTextures[395]` (`MartianSaucerBigProgressBar.cs:63`)

/// The tracked boss bar — `BigProgressBarInfo` + `BigProgressBarCache`
/// (`BigProgressBarInfo.cs:3-10`, `BigProgressBarCache.cs:3-23`) collapsed
/// into the one record the draw needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossBar {
    /// `CommonBossBigProgressBar._headIndex` / the special bars' literal —
    /// the `NPC_Head_Boss_N` sheet index.
    pub head_index: i32,
    /// `_cache.LifeCurrent` — the bar's fill and, without a shield, the text.
    pub life_current: i32,
    /// `_cache.LifeMax`.
    pub life_max: i32,
    /// `_cache.ShieldCurrent` — the Lunar Pillars' 7-arg bar.
    pub shield_current: f32,
    /// `_cache.ShieldMax`; `0` selects the 4-arg bar.
    pub shield_max: f32,
}

impl BossBar {
    fn plain(head_index: i32, life_current: i32, life_max: i32) -> Self {
        BossBar {
            head_index,
            life_current,
            life_max,
            shield_current: 0.0,
            shield_max: 0.0,
        }
    }

    /// The 7-arg overload's shield pair, only when a shield exists
    /// (`BigProgressBarHelper.cs:78-134`).
    pub fn shield(&self) -> Option<(f32, f32)> {
        (self.shield_max > 0.0).then_some((self.shield_current, self.shield_max))
    }
}

/// The world-derived inputs `Main.expertMode` / `Main.getGoodWorld` and the
/// four `NPC.ShieldStrengthTower*` statics provide the C# bar table.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BossBarEnv {
    /// `Main.expertMode` (`BigProgressBarSystem` doesn't read it; the Eater's
    /// `GetEaterOfWorldsSegmentsCount` and the Saucer's core HP do,
    /// `NPC.cs:51533-51540`, `MartianSaucerBigProgressBar.cs:39-43`.
    pub expert: bool,
    /// `Main.getGoodWorld` — the Brain's creeper count
    /// (`NPC.cs:51542-51549`).
    pub get_good_world: bool,
    /// `(ShieldStrengthTower*, ShieldStrengthTowerMax)` in solar / vortex /
    /// nebula / stardust order (`NPC.cs:6413-6419`, `:6826-6837`).
    pub tower_shields: [(i32, i32); 4],
    /// `Main.LocalPlayer.ZoneTowerSolar/Vortex/Nebula/Stardust`
    /// (`Player.cs:16818-16821`, fed by `SceneMetrics.CloseEnoughTo*Tower`
    /// in the same order as `tower_shields`): the `IsPlayerInCombatArea()`
    /// gate each Lunar Pillar bar applies (`LunarPillarBigProgessBar.cs:28-31`).
    pub tower_zones: [bool; 4],
}

thread_local! {
    /// The current frame's selected bar. `ui::draw_hud` only carries
    /// `(hp, max_hp)` across its seam, so `draw.rs` parks the full record
    /// here; a thread-local keeps the parallel test binary from sharing it.
    static SELECTED: Cell<Option<BossBar>> = const { Cell::new(None) };
    /// A08-0088 — `BigProgressBarSystem.TryTracking` requests (`Player.OnHit`,
    /// `Player.cs:6914-6917`) queued by local-player hits between the update
    /// and the draw that resolves them against `npcs` + `BossBarEnv`.
    static TRACK_REQUESTS: RefCell<Vec<u32>> = const { RefCell::new(Vec::new()) };
}

/// A08-0088 — queues one `TryTracking(victim.whoAmI)` call (`Player.OnHit`,
/// `Player.cs:6914-6917`). `uid == 0` is the port's unassigned id and never
/// resolves, so it is dropped here.
pub fn request_tracking(uid: u32) {
    if uid != 0 {
        TRACK_REQUESTS.with(|q| q.borrow_mut().push(uid));
    }
}

/// Drains the queued `TryTracking` requests in hit order (the `draw.rs` caller).
pub fn take_track_requests() -> Vec<u32> {
    TRACK_REQUESTS.with(|q| std::mem::take(&mut *q.borrow_mut()))
}

/// `Main.HealthBarDrawSettings` (`Main.cs:582`, initialised to 1):
/// `0` skips the big boss bar in layer 15 (`Main.cs:47028-47035`). No ported UI writes it,
/// so it stays 1; modelled so the call site matches the source gate. K10-10.
pub const HEALTH_BAR_DRAW_SETTINGS: u8 = 1;

/// Parks this frame's selection for `draw_fancy_bar` (the `draw.rs` caller).
pub fn set_selected(bar: Option<BossBar>) {
    SELECTED.with(|selected| selected.set(bar));
}

/// The parked selection (tests and the draw read it).
pub fn selected() -> Option<BossBar> {
    SELECTED.with(Cell::get)
}

/// `NPC.GetBossHeadTextureIndex` (`NPC.cs:7591-7640`) through the map-head
/// resolver (`map_npc_icons::boss_head_texture_index`), plus the two kinds the
/// map table predates: the Empress of Light (636, head 37) and Queen Slime
/// (657, head 38). `-1` means no head → `CommonBossBigProgressBar` refuses.
pub fn boss_head_index(n: &Npc) -> i32 {
    let head = crate::map_npc_icons::boss_head_texture_index(n);
    if head >= 0 {
        return head;
    }
    match n.kind {
        NpcKind::EmpressOfLight | NpcKind::HallowBoss => 37,
        NpcKind::QueenSlimeBoss => 38,
        _ => head,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarClass {
    Common,
    Twins,
    EaterOfWorlds,
    Brain,
    Golem,
    /// The four Lunar Pillars (`LunarPillarBigProgessBar.cs`), in
    /// `ShieldStrengthTower*` order.
    Pillar(usize),
    MoonLord,
    PirateShip,
    MartianSaucer,
    Deerclops,
    /// `NeverValidProgressBar` (`NeverValidProgressBar.cs:5-14`).
    Never,
}

/// `_bossBarsByNpcNetId` (`BigProgressBarSystem.cs:44-72`) keyed by the port
/// kind (the C# table is keyed by `netID`; the port's `net_id()` folds some
/// segments onto their head, so the explicit kind match keeps the aimed part
/// exact).
fn bar_class(kind: NpcKind) -> BarClass {
    match kind {
        NpcKind::Retinazer | NpcKind::Spazmatism => BarClass::Twins,
        NpcKind::EaterOfWorldsHead
        | NpcKind::EaterOfWorldsBody
        | NpcKind::EaterOfWorldsTail => BarClass::EaterOfWorlds,
        NpcKind::BrainOfCthulhu => BarClass::Brain,
        NpcKind::Golem | NpcKind::GolemHead => BarClass::Golem,
        NpcKind::SolarTower => BarClass::Pillar(0),
        NpcKind::VortexTower => BarClass::Pillar(1),
        NpcKind::NebulaTower => BarClass::Pillar(2),
        NpcKind::StardustTower => BarClass::Pillar(3),
        NpcKind::MoonLordHead | NpcKind::MoonLordHand | NpcKind::MoonLordCore => {
            BarClass::MoonLord
        }
        NpcKind::FlyingDutchman | NpcKind::FlyingDutchmanCannon => BarClass::PirateShip,
        NpcKind::MartianSaucerCore
        | NpcKind::MartianSaucerTurret
        | NpcKind::MartianSaucerCannon => BarClass::MartianSaucer,
        NpcKind::Deerclops => BarClass::Deerclops,
        // `NeverValidProgressBar` (`BigProgressBarSystem.cs:44-72`).
        NpcKind::GolemHeadFree
        | NpcKind::DD2EterniaCrystal
        | NpcKind::DD2LanePortal
        | NpcKind::CultistBossClone
        | NpcKind::DungeonGuardian => BarClass::Never,
        // Every other NPC rides `CommonBossBigProgressBar` (the C# default,
        // `BigProgressBarSystem.cs:12`, `:136`); its head lookup is the validity
        // gate (`CommonBossBigProgressBar.cs:23-27`), so a kind with no head
        // row draws nothing.
        _ => BarClass::Common,
    }
}

/// `BigProgressBarSystem.TryFindingNPCToTrack` (`:102-119`): scan the active
/// NPCs intersecting the screen rect inflated by 5000, keep the nearest valid
/// one. `player_center` is `Main.LocalPlayer.Center`; `screen_top_left` is
/// `Main.screenPosition` (see [`main_screen_position`]).
pub fn select_boss(
    npcs: &[Npc],
    player_center: (f32, f32),
    screen_top_left: [f32; 2],
    screen_size: [f32; 2],
    env: &BossBarEnv,
) -> Option<BossBar> {
    select_boss_index(npcs, player_center, screen_top_left, screen_size, env).map(|(_, bar)| bar)
}

/// `Main.screenPosition` for the `TryFindingNPCToTrack` rect
/// (`BigProgressBarSystem.cs:104-105`, `Main.cs:63733`, `:64278-64281`):
/// `PlayerFocusedScreenPosition()` is the camera centre minus half the
/// UNSCALED `Camera.UnscaledSize` (`Graphics/Camera.cs:10`) — no zoom — and
/// the `(int)` Rectangle construction truncates both components.
/// c2382/A08-0267: the caller passes this top-left together with the
/// `SetZoom_UI` logical `screen_size = ui_screen` (`Main.screenWidth/Height`
/// at `BigProgressBarSystem.Update`, `PlayerInput.cs:2537-2540`, `:2579-2586`),
/// not a zoom-shrunk top-left and not the physical backbuffer size.
pub fn main_screen_position(camera_center: Vec2, screen: Vec2) -> [f32; 2] {
    let p = camera_center - screen * 0.5;
    [p.x.trunc(), p.y.trunc()]
}

/// c2383 — the latched `BigProgressBarSystem._currentBar` +
/// `BigProgressBarInfo.npcIndexToAimAt` keyed by the stable `Npc.uid`
/// (`NPC.whoAmI`, `Entity.cs:8`). The port's `App::npcs` compacts on death,
/// so a `Vec` position is not a stable slot; `uid == 0` (unassigned) never
/// resolves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossBarLatch {
    uid: u32,
    /// The latched `_currentBar` class (`BigProgressBarSystem.cs:10`): kept so
    /// a vanished aimed NPC still re-validates through that class's
    /// `TryFindingAnother*Piece` redirect.
    class: BarClass,
    /// The latched NPC's `GetMatchingSpawnParams()` inputs (`NPC.cs:18180-18188`):
    /// the C# `Main.npc` slot keeps the stale aimed NPC object across a
    /// `TryFindingAnother*Piece` redirect, so the EoW / Golem / Moon Lord
    /// reference dummy is seeded from these, not from the found piece.
    difficulty: f32,
    stats_scaled_for_players: u8,
}

impl BossBarLatch {
    /// The latched NPC's stable `Npc.uid` (`uid == 0` never resolves).
    pub fn uid(&self) -> u32 {
        self.uid
    }
}

/// a13-draw-05-2 — [`select_boss`] with the tracked NPC's slot, so the caller
/// can latch it like `BigProgressBarSystem._currentBar`/`_info.npcIndexToAimAt`
/// (`BigProgressBarSystem.cs:82-92`, `:136-147`). The C# re-scans only while
/// `_currentBar == null`; otherwise it just re-validates the latched bar.
/// c2383: the returned slot is the post-`ValidateAndCollectNecessaryInfo` one
/// — the `TryFindingAnother*Piece` rewrite (`info.npcIndexToAimAt = i`,
/// e.g. `PirateShipBigProgressBar.cs:27-35`) is propagated.
pub fn select_boss_index(
    npcs: &[Npc],
    player_center: (f32, f32),
    screen_top_left: [f32; 2],
    screen_size: [f32; 2],
    env: &BossBarEnv,
) -> Option<(usize, BossBar)> {
    select_boss_resolved(npcs, player_center, screen_top_left, screen_size, env)
        .map(|(i, _, bar)| (i, bar))
}

/// c2383 — [`select_boss_index`] returning a stable-uid latch: resolves the
/// post-redirect slot to its `Npc.uid` and keeps the candidate's `_currentBar`
/// class for [`bar_for_latch`].
pub fn select_boss_latch(
    npcs: &[Npc],
    player_center: (f32, f32),
    screen_top_left: [f32; 2],
    screen_size: [f32; 2],
    env: &BossBarEnv,
) -> Option<(BossBarLatch, BossBar)> {
    let (i, class, bar) =
        select_boss_resolved(npcs, player_center, screen_top_left, screen_size, env)?;
    let n = npcs.get(i)?;
    Some((
        BossBarLatch {
            uid: n.uid,
            class,
            difficulty: n.difficulty,
            stats_scaled_for_players: n.stats_scaled_for_players,
        },
        bar,
    ))
}

/// A08-0088 — `BigProgressBarSystem.TryTracking(npcIndex)`
/// (`BigProgressBarSystem.cs:121-149`): validate one candidate directly, with
/// no on-screen rect or nearest scan, and return the latch the caller stores
/// (the `TryFindingAnother*Piece` rewrite is propagated like
/// [`select_boss_latch`]). `None` means `TryTracking` returned false and the
/// caller keeps its previous `_currentBar`/`_info`.
pub fn try_tracking(
    npcs: &[Npc],
    index: usize,
    screen_top_left: [f32; 2],
    screen_size: [f32; 2],
    env: &BossBarEnv,
) -> Option<(BossBarLatch, BossBar)> {
    let n = npcs.get(index)?;
    let class = bar_class(n.kind);
    let deerclops_rect = Rect::inflated(screen_top_left, screen_size, 960.0);
    let (resolved, bar) = validate_bar(class, Some(n), index, npcs, env, deerclops_rect, None)?;
    let r = npcs.get(resolved)?;
    Some((
        BossBarLatch {
            uid: r.uid,
            class,
            difficulty: r.difficulty,
            stats_scaled_for_players: r.stats_scaled_for_players,
        },
        bar,
    ))
}

fn select_boss_resolved(
    npcs: &[Npc],
    player_center: (f32, f32),
    screen_top_left: [f32; 2],
    screen_size: [f32; 2],
    env: &BossBarEnv,
) -> Option<(usize, BarClass, BossBar)> {
    let track = Rect::inflated(screen_top_left, screen_size, 5000.0);
    let deerclops_rect = Rect::inflated(screen_top_left, screen_size, 960.0);
    let mut best: Option<(f32, usize, BarClass, BossBar)> = None;
    for (i, n) in npcs.iter().enumerate() {
        // `BigProgressBarSystem.cs:110` only tests `nPC.active`; the port's
        // npc list holds active NPCs (the death retain sweeps the corpses), so
        // no extra `hp` gate here - the bar may outlive HP 0 by the death
        // tick, like the C#.
        let (w, h) = n.size();
        if !track.intersects(n.x, n.y, w, h) {
            continue;
        }
        let (cx, cy) = n.center();
        let dx = cx - player_center.0;
        let dy = cy - player_center.1;
        let distance = (dx * dx + dy * dy).sqrt();
        // `if (num > num2 && ...)` (`:113`): strict, so ties keep the earlier
        // slot.
        if best.as_ref().is_some_and(|(nearest, _, _, _)| distance >= *nearest) {
            continue;
        }
        let class = bar_class(n.kind);
        if let Some((resolved, bar)) =
            validate_bar(class, Some(n), i, npcs, env, deerclops_rect, None)
        {
            best = Some((distance, resolved, class, bar));
        }
    }
    best.map(|(_, i, class, bar)| (i, class, bar))
}

/// a13-draw-05-2 — the latched bar's re-validation
/// (`IBigProgressBar.ValidateAndCollectNecessaryInfo`, reached from
/// `BigProgressBarSystem.Update` at `BigProgressBarSystem.cs:87-91`): re-read
/// the stored NPC slot's bar without re-running the nearest scan.
/// c2383: this positional form cannot return a `TryFindingAnother*Piece`
/// rewrite to the caller (the caller's slot goes stale on compaction) — prefer
/// [`bar_for_latch`] (stable `Npc.uid`), or [`bar_for_npc_index_tracked`] when
/// the rewritten slot is needed.
pub fn bar_for_npc_index(
    npcs: &[Npc],
    index: usize,
    screen_top_left: [f32; 2],
    screen_size: [f32; 2],
    env: &BossBarEnv,
) -> Option<BossBar> {
    bar_for_npc_index_tracked(npcs, index, screen_top_left, screen_size, env).map(|(_, bar)| bar)
}

/// [`bar_for_npc_index`] returning the resolved slot (`TryFindingAnother*Piece`'s
/// rewrite of `info.npcIndexToAimAt`).
pub fn bar_for_npc_index_tracked(
    npcs: &[Npc],
    index: usize,
    screen_top_left: [f32; 2],
    screen_size: [f32; 2],
    env: &BossBarEnv,
) -> Option<(usize, BossBar)> {
    let n = npcs.get(index)?;
    let deerclops_rect = Rect::inflated(screen_top_left, screen_size, 960.0);
    validate_bar(bar_class(n.kind), Some(n), index, npcs, env, deerclops_rect, None)
}

/// c2383 — the stable-uid `IBigProgressBar.ValidateAndCollectNecessaryInfo`
/// (`BigProgressBarSystem.cs:87-91`): resolve the latched `Npc.uid` to its
/// current slot, re-validate through the latched `_currentBar` class and
/// return the possibly rewritten latch (`info.npcIndexToAimAt`). A missing
/// uid counts as the C# inactive aimed NPC, so the class's
/// `TryFindingAnother*Piece` scans the roster; classes without one
/// (`Common`, `Twins`, `Brain`, pillars, Deerclops, `Never`) refuse.
pub fn bar_for_latch(
    npcs: &[Npc],
    latch: &BossBarLatch,
    screen_top_left: [f32; 2],
    screen_size: [f32; 2],
    env: &BossBarEnv,
) -> Option<(BossBarLatch, BossBar)> {
    if latch.uid == 0 {
        return None;
    }
    let aimed_index = npcs.iter().position(|n| n.uid != 0 && n.uid == latch.uid);
    let aimed = aimed_index.map(|i| &npcs[i]);
    let deerclops_rect = Rect::inflated(screen_top_left, screen_size, 960.0);
    let (resolved, bar) = validate_bar(
        latch.class,
        aimed,
        aimed_index.unwrap_or(0),
        npcs,
        env,
        deerclops_rect,
        Some((latch.difficulty, latch.stats_scaled_for_players)),
    )?;
    let n = npcs.get(resolved)?;
    Some((
        BossBarLatch {
            uid: n.uid,
            class: latch.class,
            difficulty: n.difficulty,
            stats_scaled_for_players: n.stats_scaled_for_players,
        },
        bar,
    ))
}

/// The `nPC` whose `GetMatchingSpawnParams()` (`NPC.cs:18180-18188`) seeds a
/// redirected bar's reference dummy: `TryFindingAnother*Piece` only rewrites
/// `info.npcIndexToAimAt`, so the C# EoW / Golem / Moon Lord bars keep the
/// original aimed NPC object. A vanished latch uid has no `Npc` left in the
/// port roster, so stamp the latched slot's `difficulty` and
/// `stats_scaled_for_players` (the only two fields `scaled_reference_max`
/// reads) onto the found piece.
fn redirected_spawn_seed(found: &Npc, latch_spawn: Option<(f32, u8)>) -> Npc {
    let mut seed = found.clone();
    if let Some((difficulty, players)) = latch_spawn {
        seed.difficulty = difficulty;
        seed.stats_scaled_for_players = players;
    }
    seed
}

/// One `ValidateAndCollectNecessaryInfo` call for the latched `_currentBar`
/// class (`BigProgressBarSystem.cs:88-91`) plus the class's
/// `TryFindingAnother*Piece` rewrite of `info.npcIndexToAimAt` (c2383):
/// `aimed` is `None` when the latched slot is gone. Returns the resolved
/// aimed slot and the bar.
fn validate_bar(
    class: BarClass,
    aimed: Option<&Npc>,
    aimed_index: usize,
    npcs: &[Npc],
    env: &BossBarEnv,
    deerclops_rect: Rect,
    latch_spawn: Option<(f32, u8)>,
) -> Option<(usize, BossBar)> {
    match class {
        BarClass::Common => {
            let n = aimed?;
            let head_index = boss_head_index(n);
            (head_index >= 0)
                .then(|| (aimed_index, BossBar::plain(head_index, n.hp, n.max_hp)))
        }
        BarClass::Twins => {
            let n = aimed?;
            Some((aimed_index, twins_bar(n, npcs)))
        }
        BarClass::EaterOfWorlds => {
            // `EaterOfWorldsProgressBar.cs:24-28`: `!nPC.active` →
            // `TryFindingAnotherEOWPiece` (`:56-68`) scans `Main.npc` for the
            // first active 13/14/15 segment. The reference dummy still uses
            // the original aimed `nPC`'s spawn params (`:31`).
            match aimed {
                Some(n) => Some((aimed_index, eater_of_worlds_bar(npcs, n, env))),
                None => {
                    let i = live_piece_index(npcs, |k| {
                        matches!(
                            k,
                            NpcKind::EaterOfWorldsHead
                                | NpcKind::EaterOfWorldsBody
                                | NpcKind::EaterOfWorldsTail
                        )
                    })?;
                    let seed = redirected_spawn_seed(&npcs[i], latch_spawn);
                    Some((i, eater_of_worlds_bar(npcs, &seed, env)))
                }
            }
        }
        BarClass::Brain => {
            let n = aimed?;
            Some((aimed_index, brain_bar(n, npcs, env)))
        }
        BarClass::Golem => {
            // `GolemHeadProgressBar.cs:27-31` + `TryFindingAnotherGolemPiece`
            // (`:58-70`) for the body 245 / head 246 pair; the dummies still
            // read the original aimed `nPC`'s spawn params (`:33-36`).
            match aimed {
                Some(n) => Some((aimed_index, golem_bar(npcs, n, env))),
                None => {
                    let i = live_piece_index(npcs, |k| {
                        matches!(k, NpcKind::Golem | NpcKind::GolemHead)
                    })?;
                    let seed = redirected_spawn_seed(&npcs[i], latch_spawn);
                    Some((i, golem_bar(npcs, &seed, env)))
                }
            }
        }
        BarClass::Pillar(index) => {
            let n = aimed?;
            pillar_bar(n, env, index).map(|bar| (aimed_index, bar))
        }
        BarClass::MoonLord => {
            // `MoonLordProgressBar.cs:27-31`: `(!nPC.active || IsInBadAI(nPC))`
            // → `TryFindingAnotherMoonLordPiece` (`:79-91`). A vanished latch
            // uid is the C# inactive aimed slot, so it takes the same scan.
            // The dummies keep the original aimed `nPC`'s spawn params
            // (`:33-40`) even when the index redirects to the found piece.
            match aimed {
                Some(n) if !moon_lord_bad_ai(n) => {
                    moon_lord_bar(n, npcs, env).map(|bar| (aimed_index, bar))
                }
                _ => {
                    let i = npcs.iter().position(|m| {
                        is_moon_lord_piece(m.kind) && !moon_lord_bad_ai(m)
                    })?;
                    let bar = match aimed {
                        Some(n) => moon_lord_bar(n, npcs, env),
                        None => {
                            let seed = redirected_spawn_seed(&npcs[i], latch_spawn);
                            moon_lord_bar(&seed, npcs, env)
                        }
                    }?;
                    Some((i, bar))
                }
            }
        }
        BarClass::PirateShip => {
            // `PirateShipBigProgressBar.cs:27-35`: `!nPC.active || nPC.type != 491`
            // → `TryFindingAnotherPirateShipPiece` (`:64-76`) for the ship 491.
            let (index, reference) = match aimed {
                Some(n) if n.kind == NpcKind::FlyingDutchman => (aimed_index, n),
                _ => {
                    let i = live_piece_index(npcs, |k| k == NpcKind::FlyingDutchman)?;
                    (i, &npcs[i])
                }
            };
            Some((index, pirate_ship_bar(npcs, reference, env)))
        }
        BarClass::MartianSaucer => {
            // `MartianSaucerBigProgressBar.cs:29-37`: `!nPC.active || nPC.type != 395`
            // → `TryFindingAnotherMartianSaucerPiece` (`:69-81`) for the core 395.
            let (index, reference) = match aimed {
                Some(n) if n.kind == NpcKind::MartianSaucerCore => (aimed_index, n),
                _ => {
                    let i = live_piece_index(npcs, |k| k == NpcKind::MartianSaucerCore)?;
                    (i, &npcs[i])
                }
            };
            Some((index, martian_saucer_bar(npcs, reference, env)))
        }
        BarClass::Deerclops => {
            let n = aimed?;
            deerclops_bar(n, npcs, deerclops_rect).map(|bar| (aimed_index, bar))
        }
        BarClass::Never => None,
    }
}

/// `TryFindingAnother*Piece`'s scan (`Main.npc` order): the first live
/// (active) piece of the family, the `Vec` position standing in for the C#
/// slot.
fn live_piece_index(npcs: &[Npc], pred: impl Fn(NpcKind) -> bool) -> Option<usize> {
    npcs.iter().position(|n| pred(n.kind))
}

/// `TwinsBigProgressBar.ValidateAndCollectNecessaryInfo` (`:11-38`): the
/// aimed twin plus the first active other twin.
fn twins_bar(aimed: &Npc, npcs: &[Npc]) -> BossBar {
    let other_kind = match aimed.kind {
        NpcKind::Retinazer => NpcKind::Spazmatism,
        _ => NpcKind::Retinazer,
    };
    let mut current = aimed.hp;
    let mut max = aimed.max_hp;
    if let Some(other) = npcs.iter().find(|n| n.kind == other_kind) {
        current += other.hp;
        max += other.max_hp;
    }
    BossBar::plain(boss_head_index(aimed), current, max)
}

/// `EaterOfWorldsProgressBar.ValidateAndCollectNecessaryInfo` (`:17-42`): all
/// live 13/14/15 segments against `body.lifeMax * (segments + 2)`.
fn eater_of_worlds_bar(npcs: &[Npc], aimed: &Npc, env: &BossBarEnv) -> BossBar {
    let segments = if env.expert { 70 } else { 65 } + 2; // `NPC.cs:51533-51540`
    // `_segmentForReference.SetDefaults(14, nPC.GetMatchingSpawnParams())`
    // then `lifeMax * num2` (`EaterOfWorldsProgressBar.cs:31-33`): the scaled
    // reference body, not the static kind base (c2385).
    let max = live_piece_max(npcs, NpcKind::EaterOfWorldsBody, aimed, env) * segments;
    let current = npcs
        .iter()
        .filter(|n| {
            matches!(
                n.kind,
                NpcKind::EaterOfWorldsHead
                    | NpcKind::EaterOfWorldsBody
                    | NpcKind::EaterOfWorldsTail
            )
        })
        .map(|n| n.hp)
        .sum();
    BossBar::plain(HEAD_EATER_OF_WORLDS, current, max)
}

/// `BrainOfCthuluBigProgressBar.ValidateAndCollectNecessaryInfo` (`:17-44`):
/// the brain plus every live creeper. The max pool is the SCALED reference
/// creeper `_creeperForReference.SetDefaults(267, nPC.GetMatchingSpawnParams())`
/// then `_creeperForReference.lifeMax * count` (`BrainOfCthuluBigProgressBar.cs:29-31`;
/// `NPC.cs:18180-18186`), not the base `NpcKind::Creeper.max_hp()`.
fn brain_bar(aimed: &Npc, npcs: &[Npc], env: &BossBarEnv) -> BossBar {
    let creepers = if env.get_good_world { 40 } else { 20 }; // `NPC.cs:51542-51549`
    let max = aimed.max_hp + scaled_creeper_max(aimed, env) * creepers;
    let current = aimed.hp
        + npcs
            .iter()
            .filter(|n| n.kind == NpcKind::Creeper)
            .map(|n| n.hp)
            .sum::<i32>();
    BossBar::plain(HEAD_BRAIN, current, max)
}

/// The reference creeper's `lifeMax` after `NPC.SetDefaults(267,
/// nPC.GetMatchingSpawnParams())` (`BrainOfCthuluBigProgressBar.cs:29`):
/// `GetMatchingSpawnParams` hands `ScaleStats` the aimed NPC's `difficulty`
/// and `statsAreScaledForThisManyPlayers` (`NPC.cs:18180-18186`), and
/// `ScaleStats` applies them to the type-267 `SetDefaults` row — `lifeMax 100,
/// damage 20, defense 10, knockBackResist 0.8` (`NPC.cs:12496-12508`).
/// Type 267 is `DontDoHardmodeScaling` (`NPCID.cs:4442`), so `hardMode` does
/// not enter the result; the 266/267 tweak is `num2 = 0.85` and
/// `num3 *= 0.85` (`NPC.cs:18300-18303`): Expert `100 * 2.0 * 0.85 = 170`,
/// Master `100 * 3.0 * 0.85 * 0.85 = 216.75 -> 217` (banker's round).
fn scaled_creeper_max(aimed: &Npc, env: &BossBarEnv) -> i32 {
    let base_life = NpcKind::Creeper.max_hp();
    let players = aimed.stats_scaled_for_players.max(1) as i32;
    let mut s = crate::npc_scaling::ScalingStats {
        npc_type: NpcKind::Creeper.cs_id() as i32,
        life: base_life,
        life_max: base_life,
        damage: NpcKind::Creeper.contact_damage(), // 20 (`NPC.cs:12501`)
        defense: 10,                               // `NPC.cs:12502`
        value: 0.0,
        knockback_resist: 0.8, // `NPC.cs:12508`
        scale: 1.0,
        boss: false,
        friendly: false,
        town_npc: false,
        difficulty: aimed.difficulty,
        def_damage: 0,
        def_defense: 0,
        def_life_max: base_life,
        stats_scaled_for_players: players,
    };
    let no_npcs = |_: i32| false;
    let scaling_env = crate::npc_scaling::ScalingEnv {
        difficulty: aimed.difficulty,
        // Type 267 skips `ScaleStats_ForExpertHardmode` (DontDoHardmodeScaling),
        // so the unmodelled `Main.hardMode` cannot change its lifeMax.
        hard_mode: false,
        get_good_world: env.get_good_world,
        downed_plant_boss: false,
        net_mode: 0,
        any_npcs: &no_npcs,
    };
    crate::npc_scaling::scale_stats(
        &mut s,
        &scaling_env,
        Some(players),
        Some(aimed.difficulty),
        &[],
    );
    s.life_max
}

/// `GolemHeadProgressBar.ValidateAndCollectNecessaryInfo` (`:20-47`): the body
/// (245) and head (246) share one pool.
fn golem_bar(npcs: &[Npc], aimed: &Npc, env: &BossBarEnv) -> BossBar {
    let max = live_piece_max(npcs, NpcKind::Golem, aimed, env)
        + live_piece_max(npcs, NpcKind::GolemHead, aimed, env);
    let current = npcs
        .iter()
        .filter(|n| matches!(n.kind, NpcKind::Golem | NpcKind::GolemHead))
        .map(|n| n.hp)
        .sum();
    BossBar::plain(HEAD_GOLEM, current, max)
}

/// `LunarPillarBigProgessBar.ValidateAndCollectNecessaryInfo` (`:12-42`): the
/// pillar plus its shield, gated by the local player's
/// `IsPlayerInCombatArea()` — the pillar's own `ZoneTower*` flag
/// (`SolarFlarePillarBigProgressBar.cs:15-18` etc., `:28-31`).
fn pillar_bar(n: &Npc, env: &BossBarEnv, index: usize) -> Option<BossBar> {
    // `:28-31`: `!IsPlayerInCombatArea()` refuses the bar.
    if !env.tower_zones.get(index).copied().unwrap_or(false) {
        return None;
    }
    if n.ai[2] == 1.0 {
        return None;
    }
    let head_index = boss_head_index(n);
    if head_index < 0 {
        return None;
    }
    let (shield_current, shield_max) = env.tower_shields.get(index).copied().unwrap_or((0, 0));
    Some(BossBar {
        head_index,
        life_current: n.hp,
        life_max: n.max_hp,
        shield_current: shield_current as f32,
        shield_max: shield_max as f32,
    })
}

/// `MoonLordProgressBar.ValidateAndCollectNecessaryInfo` (`:20-50`): the three
/// parts share a pool, filtered by `IsInBadAI`.
fn moon_lord_bar(aimed: &Npc, npcs: &[Npc], env: &BossBarEnv) -> Option<BossBar> {
    let target_valid = !moon_lord_bad_ai(aimed);
    let has_piece = npcs.iter().any(|n| {
        is_moon_lord_piece(n.kind) && !moon_lord_bad_ai(n)
    });
    if !target_valid && !has_piece {
        return None;
    }
    let max = live_piece_max(npcs, NpcKind::MoonLordCore, aimed, env)
        + live_piece_max(npcs, NpcKind::MoonLordHead, aimed, env)
        + live_piece_max(npcs, NpcKind::MoonLordHand, aimed, env) * 2;
    let current = npcs
        .iter()
        .filter(|n| is_moon_lord_piece(n.kind) && !moon_lord_bad_ai(n))
        .map(|n| n.hp)
        .sum();
    Some(BossBar::plain(HEAD_MOON_LORD, current, max))
}

fn is_moon_lord_piece(kind: NpcKind) -> bool {
    matches!(
        kind,
        NpcKind::MoonLordHead | NpcKind::MoonLordHand | NpcKind::MoonLordCore
    )
}

/// B06 / a12-s01-2 / c2385: the C# aggregate bars build their max pool from a
/// fresh reference dummy seeded with the aimed NPC's spawn params —
/// `MoonLordProgressBar.cs:33-40`, `GolemHeadProgressBar.cs:33-36`,
/// `EaterOfWorldsProgressBar.cs:31-33`, `PirateShipBigProgressBar.cs:37-38`,
/// `MartianSaucerBigProgressBar.cs:41-47` — so the max is the SCALED lifeMax,
/// never the Classic `NpcKind::max_hp()`. A live part already carries the
/// spawn-scaled `max_hp`; when a part kind is dead/absent reproduce the
/// reference dummy via [`scaled_reference_max`].
fn live_piece_max(npcs: &[Npc], kind: NpcKind, aimed: &Npc, env: &BossBarEnv) -> i32 {
    npcs.iter()
        .find(|n| n.kind == kind)
        .map_or_else(|| scaled_reference_max(kind, aimed, env), |n| n.max_hp)
}

/// `_referenceDummy.SetDefaults(kind, nPC.GetMatchingSpawnParams())`
/// (`NPC.cs:17900`, `:18180-18188`, `:18190-18213`): the base `SetDefaults`
/// row (`entry_stats`) scaled through `ScaleStats` with the aimed NPC's
/// `statsAreScaledForThisManyPlayers` and `difficulty` overrides.
fn scaled_reference_max(kind: NpcKind, aimed: &Npc, env: &BossBarEnv) -> i32 {
    let raw = crate::npc::entry_stats(kind, crate::npc::SlimeVariant::Blue);
    let npc_type = i32::from(crate::npc::wire_net_id(kind));
    let players = aimed.stats_scaled_for_players.max(1) as i32;
    let mut s = crate::npc_scaling::ScalingStats {
        npc_type,
        life: raw.hp,
        life_max: raw.hp,
        damage: raw.damage,
        defense: raw.defense,
        value: raw.value,
        knockback_resist: raw.kb,
        scale: 1.0,
        boss: crate::bestiary_data::set_defaults_boss(npc_type),
        friendly: false,
        town_npc: false,
        difficulty: aimed.difficulty,
        def_damage: raw.damage,
        def_defense: raw.defense,
        def_life_max: raw.hp,
        stats_scaled_for_players: players,
    };
    let no_npcs = |_: i32| false;
    let scaling_env = crate::npc_scaling::ScalingEnv {
        difficulty: aimed.difficulty,
        // `NPC.cs:18557-18605`'s expert-hardmode bump never fires for these
        // aggregate pieces: EoW 13-15 are `DontDoHardmodeScaling`
        // (`npc_scaling.rs:98`) and every other piece is `boss` / has
        // `lifeMax >= 1000`, so `Main.hardMode` cannot change their lifeMax.
        hard_mode: false,
        get_good_world: env.get_good_world,
        downed_plant_boss: false,
        net_mode: 0,
        any_npcs: &no_npcs,
    };
    crate::npc_scaling::scale_stats(
        &mut s,
        &scaling_env,
        Some(players),
        Some(aimed.difficulty),
        &[],
    );
    s.life_max
}

/// `MoonLordProgressBar.IsInBadAI` (`:54-69`).
fn moon_lord_bad_ai(n: &Npc) -> bool {
    if n.kind == NpcKind::MoonLordCore {
        if n.ai[0] == 2.0 || n.ai[0] == -1.0 {
            return true;
        }
        // The core's own `localAI[3]` init latch (`NPC.cs:41163-41168`), not
        // the HEAD's `localAI[3]` lid frame (`moon_local[3]`,
        // `NPC.cs:42364-42380`).
        if !n.moon_spawn_latch {
            return true;
        }
    }
    n.ai[0] == -2.0 || n.ai[0] == -3.0
}

/// `PirateShipBigProgressBar.ValidateAndCollectNecessaryInfo` (`:20-53`): the
/// ship's four cannons. `PirateShipBigProgressBar.cs:40-51` walks the four
/// `nPC.ai[0..4]` cannon slot ids and sums only those active 492 entries; the
/// port carries the ship→cannon link on the cannon side as the ship's stable
/// uid (`Npc.carrier_uid`, `world_sim/npcs.rs`'s crew pre-pass), so only the
/// cannons linked to `ship` count — an unlinked/stray 492 does not. `ship` is
/// the validated/redirected aimed NPC (`:27-35`) whose spawn params seed the
/// reference cannon (`:37-38`).
fn pirate_ship_bar(npcs: &[Npc], ship: &Npc, env: &BossBarEnv) -> BossBar {
    let max = live_piece_max(npcs, NpcKind::FlyingDutchmanCannon, ship, env) * 4;
    let current = npcs
        .iter()
        .filter(|n| {
            ship.uid != 0
                && n.kind == NpcKind::FlyingDutchmanCannon
                && n.carrier_uid == ship.uid
        })
        .map(|n| n.hp)
        .sum();
    BossBar::plain(HEAD_PIRATE_SHIP, current, max)
}

/// `MartianSaucerBigProgressBar.ValidateAndCollectNecessaryInfo` (`:22-58`):
/// the core (395) must exist; classic counts the two cannons + two turrets,
/// expert also counts the core. `core` is the validated/redirected aimed NPC
/// (`:29-37`) whose spawn params seed the reference dummies (`:39-47`).
fn martian_saucer_bar(npcs: &[Npc], core: &Npc, env: &BossBarEnv) -> BossBar {
    let max = (if env.expert {
        live_piece_max(npcs, NpcKind::MartianSaucerCore, core, env)
    } else {
        0
    }) + live_piece_max(npcs, NpcKind::MartianSaucerCannon, core, env) * 2
        + live_piece_max(npcs, NpcKind::MartianSaucerTurret, core, env) * 2;
    let current = npcs
        .iter()
        .filter(|n| {
            matches!(
                n.kind,
                NpcKind::MartianSaucerCore
                    | NpcKind::MartianSaucerCannon
                    | NpcKind::MartianSaucerTurret
            ) && (env.expert || n.kind != NpcKind::MartianSaucerCore)
        })
        .map(|n| n.hp)
        .sum();
    BossBar::plain(HEAD_MARTIAN_SAUCER, current, max)
}

/// `DeerclopsBigProgressBar.ValidateAndCollectNecessaryInfo` (`:11-34`) +
/// `NPC.IsDeerclopsHostile` (`NPC.cs:44487-44509`): states 6/7/8 must keep the
/// boss on screen (the `Inflate(960, 960)` rect). `IsDeerclopsHostile` reads
/// the static `NPC.deerclopsBoss` slot (`NPC.cs:6145`, set by OnSpawn `:8454`
/// / `AI_123` `:44513`), not the aimed NPC; the port's dense roster holds the
/// active NPCs in spawn order, so the tracked boss is the last `Deerclops`
/// member. Life and head index stay the aimed NPC's (`:23-32`).
fn deerclops_bar(aimed: &Npc, npcs: &[Npc], on_screen: Rect) -> Option<BossBar> {
    let boss = npcs.iter().rev().find(|n| n.kind == NpcKind::Deerclops)?;
    let state = boss.ai[0] as i32;
    if (6..=8).contains(&state) {
        let (w, h) = boss.size();
        if !on_screen.intersects(boss.x, boss.y, w, h) {
            return None;
        }
    }
    let head_index = boss_head_index(aimed);
    (head_index >= 0).then(|| BossBar::plain(head_index, aimed.hp, aimed.max_hp))
}

/// The `Rectangle` intersection the C# trackers use (floats stand in for the
/// `(int)` hitbox; the 5000 px inflate makes sub-pixel truncation inert).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Rect {
    fn inflated(top_left: [f32; 2], size: [f32; 2], inflate: f32) -> Self {
        Rect {
            left: top_left[0] - inflate,
            top: top_left[1] - inflate,
            right: top_left[0] + size[0] + inflate,
            bottom: top_left[1] + size[1] + inflate,
        }
    }

    fn intersects(&self, x: f32, y: f32, width: f32, height: f32) -> bool {
        x < self.right && x + width > self.left && y < self.bottom && y + height > self.top
    }
}

/// `BigProgressBarHelper.DrawFancyBar` (`BigProgressBarHelper.cs:25-57`) with
/// the frame's selected bar (see [`select_boss`]): the `current`/`max` fill,
/// the selected boss's whole `NPC_Head_Boss_N` sheet (`value.Frame()` =
/// the full sheet, `Utils.cs:1344-1349`) and the shield overlay when the
/// selection carries one (the Lunar Pillars' 7-arg overload, `:72-126`).
/// Draws nothing when `ui_boss_bar` is missing (`Lookups::default()`).
///
/// `show_text` is `BigProgressBarSystem.ShowText` — the `ShowBossBarHealthText`
/// config key (`BigProgressBarSystem.cs:231` Put / `:236` Get), default `true`
/// in the static ctor (`:259`): with it off the bar, the frame and the head
/// icon still draw (`:48-52`) and only the `current / max` numbers disappear
/// (`:56-59`), which is the port's `boss_bar_text` setting.
pub fn draw_fancy_bar(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    current: i32,
    max: i32,
    show_text: bool,
) {
    let selection = selected();
    let head_index = selection.map_or(DEFAULT_HEAD_INDEX, |bar| bar.head_index);
    let shield = selection.and_then(|bar| bar.shield());
    draw_fancy_bar_inner(
        r,
        lookups,
        screen,
        current as f32,
        max as f32,
        head_index,
        shield,
        show_text,
    );
}

/// The 4-arg body plus the 7-arg overload's shield pair (`:72-126`).
#[allow(clippy::too_many_arguments)]
fn draw_fancy_bar_inner(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    screen: Vec2,
    life_current: f32,
    life_max: f32,
    head_index: i32,
    shield: Option<(f32, f32)>,
    show_text: bool,
) {
    // Missing `UI_BossBar` (PNG-only run, `Lookups::default()`) draws nothing.
    if lookups.ui_boss_bar.is_none() {
        return;
    }
    // The one UV path: the `bar_srcs()` rects fed through
    // `Lookups::boss_bar_uv` with `row = 0` and `sy` = the rect's absolute
    // sheet `y` (the helper adds `row * (sheet height / 6)`).
    let uv = |src: [f32; 4]| {
        lookups.boss_bar_uv(
            0,
            src[0] as u32,
            src[1] as u32,
            src[2] as u32,
            src[3] as u32,
        )
    };
    let srcs = bar_srcs();
    let bar = bar_rect(screen);
    let vector = frame_origin(screen); // `rectangle.TopLeft() - p2.ToVector2()` (`:47`)

    // 1. backdrop (`:48`): `Color.White * 0.2f` (`:32`) dims every channel —
    //    XNA byte truncation gives (51, 51, 51, 51), not white at alpha 0.2.
    if let Some(backdrop_uv) = uv(srcs[0]) {
        let dim = color::tint(color::mul([255, 255, 255, 255], 0.2));
        r.push_ui_sprite(vector, [srcs[0][2], srcs[0][3]], backdrop_uv, dim);
    }
    // 2. body (`:49`): the 2x22 fill strip stretched to `num2` px wide (the
    //    original scales the source by `num2 / value3.Width = num2 / 2`; the
    //    port stretches the destination instead).
    let num2 = fill_width(life_current, life_max);
    if let Some(body_uv) = uv(srcs[1]) {
        r.push_ui_sprite(
            [bar[0], bar[1]],
            [num2 as f32, srcs[1][3]],
            body_uv,
            TEXT_COLOR,
        );
    }
    // 3. cap (`:50`): 2 px wide, at `rectangle.TopLeft() + (num2 - 2, 0)`.
    if let Some(cap_uv) = uv(srcs[2]) {
        r.push_ui_sprite(
            [bar[0] + num2 as f32 - 2.0, bar[1]],
            [srcs[2][2], srcs[2][3]],
            cap_uv,
            TEXT_COLOR,
        );
    }
    // 4. shield body + cap (`:111-112`), before the frame rows: the 7-arg
    //    overload draws the shield fill over the life fill.
    if let Some((shield_current, shield_max)) = shield {
        let num4 = fill_width(shield_current, shield_max);
        let shield_srcs = shield_srcs();
        if let Some(body_uv) = uv(shield_srcs[0]) {
            r.push_ui_sprite(
                [bar[0], bar[1]],
                [num4 as f32, shield_srcs[0][3]],
                body_uv,
                TEXT_COLOR,
            );
        }
        if let Some(cap_uv) = uv(shield_srcs[1]) {
            r.push_ui_sprite(
                [bar[0] + num4 as f32 - 2.0, bar[1]],
                [shield_srcs[1][2], shield_srcs[1][3]],
                cap_uv,
                TEXT_COLOR,
            );
        }
    }
    // 5. frame (`:51`/`:113`): `value.Frame(1, verticalFrames)` = row-0 whole.
    if let Some(frame_uv) = uv(srcs[3]) {
        r.push_ui_sprite(vector, [srcs[3][2], srcs[3][3]], frame_uv, TEXT_COLOR);
    }
    // 6. icon (`:52`/`:114`): the selected `NPC_Head_Boss_N` sheet centred
    //    on `vector + (4, 20) + (26, 28) / 2` for the 4-arg path (`:52`, the
    //    C# literal) and on `vector + (4, 20) + Size() / 2` for the 7-arg
    //    shield path (`:114`); the runtime `Size()` (`Utils.cs:1364-1367`) is
    //    the draw origin in both. A missing sheet falls back to the old
    //    `ui_boss_head` (King Slime).
    let head = (head_index >= 0)
        .then(|| {
            lookups
                .npc_boss_heads
                .get(head_index as usize)
                .copied()
                .flatten()
        })
        .flatten()
        .or(lookups.ui_boss_head);
    if let Some(head) = head {
        let size = [head.width as f32, head.height as f32];
        // `:52` (4-arg) centres on the `(26, 28) / 2` literal; the 7-arg
        // shielded overload (`:114`) centres on `barIconFrame.Size() / 2`, so
        // its draw position is `vector + (4, 20) + Size()/2` and the sheet's
        // top-left lands at `vector + (4, 20)` for any sheet size.
        let center = if shield.is_some() {
            [
                vector[0] + 4.0 + size[0] / 2.0,
                vector[1] + 20.0 + size[1] / 2.0,
            ]
        } else {
            icon_center(screen)
        };
        let top_left = [center[0] - size[0] / 2.0, center[1] - size[1] / 2.0];
        if let Some(icon_uv) = lookups.hud_uv(Some(&head)) {
            r.push_ui_sprite(top_left, size, icon_uv, TEXT_COLOR);
        }
    }
    // 7. `if (BigProgressBarSystem.ShowText) DrawHealthText(...)`
    //    (`:56-59`/`:123-133`): the `ShowBossBarHealthText` key
    //    (`BigProgressBarSystem.cs:231`/`:236`, static default `true` `:259`)
    //    drives the port's `boss_bar_text`, so an off flag drops only the
    //    numbers — never the bar. With a live shield the 7-arg overload shows
    //    the shield numbers, else the life numbers (`:117-124`).
    let (text_current, text_max) = match shield {
        Some((shield_current, shield_max)) if shield_current > 0.0 => {
            (shield_current, shield_max)
        }
        _ => (life_current, life_max),
    };
    if let Some((slash, current_text, max_text)) =
        health_texts(show_text, text_current as i32, text_max as i32)
    {
        draw_health_text(r, lookups, bar, slash, &current_text, &max_text);
    }
}

/// `BigProgressBarHelper.cs:56-59` gate + `DrawHealthText` (`:59-70`): the three
/// strings the numbers pass draws — the `"/"` literal (`:64`),
/// `((int)current).ToString()` (`:66`) and `((int)max).ToString()` (`:68`) — or
/// `None` when `BigProgressBarSystem.ShowText` is off, which is the only thing
/// the flag hides (`:53` guards nothing else).
pub fn health_texts(
    show_text: bool,
    current: i32,
    max: i32,
) -> Option<(&'static str, String, String)> {
    show_text.then(|| ("/", format!("{current}"), format!("{max}")))
}

/// `BigProgressBarHelper.cs:62-63`: the anchor `area.Center + (0, 1)`, where
/// `area` is `bar_rect`'s 456x22 rectangle (`:28`/`:46`) — `health_text_positions`
/// measures the three draw top-lefts from it.
pub fn health_text_anchor(bar: [f32; 4]) -> [f32; 2] {
    [
        bar[0] + bar[2] / 2.0,
        bar[1] + bar[3] / 2.0 + 1.0, // `+ new Vector2(0f, 1f)` (`:63`)
    ]
}

/// `BigProgressBarHelper.DrawHealthText` (`:59-70`) — the private method the
/// `ShowText` gate calls. Each pass draws at `point - origin`
/// (`Utils.cs:2655`), with origins `MeasureString(text) * 0.5f`, `* (1, 0.5f)` at
/// `anchor.x - 5` and `* (0, 0.5f)` at `anchor.x + 5` (`:64-69`), all through
/// `health_text_positions` and the shared four-way border pass.
fn draw_health_text(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    bar: [f32; 4],
    slash: &str,
    current_text: &str,
    max_text: &str,
) {
    // `MeasureString(text).Y` per string (`:61`, `:65-69`): the `/`, current
    // and max passes each measure their own text (glyph `Padding.Height`
    // floor, `DynamicSpriteFont.cs:311`; A09-0386).
    let (slash_at, current_at, max_at) = health_text_positions(
        health_text_anchor(bar),
        [
            hud_item_text_width(r, lookups, slash, 1.0),
            item_text_height(lookups, slash),
        ],
        [
            hud_item_text_width(r, lookups, current_text, 1.0),
            item_text_height(lookups, current_text),
        ],
        [
            hud_item_text_width(r, lookups, max_text, 1.0),
            item_text_height(lookups, max_text),
        ],
    );
    draw_border_string_four_way(r, lookups, slash_at, slash);
    draw_border_string_four_way(r, lookups, current_at, current_text);
    draw_border_string_four_way(r, lookups, max_at, max_text);
}

/// `BigProgressBarHelper.cs:47` + `Utils.cs:961-964`:
/// `CenteredRectangle(screen * (0.5, 1) + (0, -50), (456, 22))` — all four
/// components `(int)`-truncated. == (572, 839, 456, 22) at 1600x900.
pub fn bar_rect(screen: Vec2) -> [f32; 4] {
    // `Main.ScreenSize.ToVector2() * new Vector2(0.5f, 1f) + new Vector2(0f, -50f)`
    // (`:46`); `p = (456, 22)` (`:28`).
    let center = [screen.x * 0.5, screen.y - 50.0];
    // `(int)(center.X - size.X / 2f)`, `(int)(center.Y - size.Y / 2f)`,
    // `(int)size.X`, `(int)size.Y` (`Utils.cs:961-964`).
    [
        (center[0] - 456.0 / 2.0) as i32 as f32,
        (center[1] - 22.0 / 2.0) as i32 as f32,
        456.0,
        22.0,
    ]
}

/// `BigProgressBarHelper.cs:33-35`: `num2 = (int)(456f * current/max)`,
/// `num2 -= num2 % 2` — an even 0..=456 for `0 <= current <= max`.
pub fn fill_width(current: f32, max: f32) -> i32 {
    let num = current / max; // `float num = lifeAmount / lifeMax;` (`:33`)
    let mut num2 = (456.0f32 * num) as i32; // `(int)((float)p.X * num)` (`:34`)
    num2 -= num2 % 2; // (`:35`)
    num2
}

/// The four source rects on the 516x348 `UI_BossBar` (six 516x58 rows,
/// `Frame(1, 6, 0, row)` = `Utils.cs:1344-1349`), indexed
/// (backdrop, body, cap, frame): (0,174,516,58) `:31` | (32,140,2,22) `:36-40` |
/// (32,82,2,22) `:41-45` | (0,0,516,58) `:51`.
pub fn bar_srcs() -> [[f32; 4]; 4] {
    // `p2 = (32, 24)` (`:29`): the body/cap offsets are `X += p2.X, Y += p2.Y`,
    // `Width = 2`, `Height = p.Y` (`:37-40`, `:42-45`).
    [
        [0.0, 174.0, 516.0, 58.0], // backdrop: `value.Frame(1, 6, 0, 3)` (`:31`)
        [32.0, 140.0, 2.0, 22.0],  // body: `Frame(1, 6, 0, 2)` + `p2` (`:36-40`)
        [32.0, 82.0, 2.0, 22.0],   // cap: `Frame(1, 6, 0, 1)` + `p2` (`:41-45`)
        [0.0, 0.0, 516.0, 58.0],   // frame: `value.Frame(1, verticalFrames)` (`:51`)
    ]
}

/// The shielded overload's two source rects (`BigProgressBarHelper.cs:102-111`),
/// indexed (body, cap): `Frame(1, 6, 0, 5)` + `p2` = (32, 314, 2, 22) and
/// `Frame(1, 6, 0, 4)` + `p2` = (32, 256, 2, 22).
pub fn shield_srcs() -> [[f32; 4]; 2] {
    [
        [32.0, 314.0, 2.0, 22.0], // shield body: `Frame(1, 6, 0, 5)` + `p2` (`:102-106`)
        [32.0, 256.0, 2.0, 22.0], // shield cap: `Frame(1, 6, 0, 4)` + `p2` (`:107-111`)
    ]
}

/// `BigProgressBarHelper.cs:47` + `:52`: the frame origin
/// `bar_rect.TopLeft() - (32, 24)` and the icon centre
/// `vector + (4, 20) + (26, 28) / 2` — `(26,28)` is the C# literal, NOT
/// `barIconFrame.Size()` (plan Uncertainty 9). At 1600x900: (540, 815) and
/// (557, 849).
pub fn frame_origin(screen: Vec2) -> [f32; 2] {
    let bar = bar_rect(screen);
    [bar[0] - 32.0, bar[1] - 24.0] // `rectangle.TopLeft() - p2.ToVector2()` (`:47`)
}

pub fn icon_center(screen: Vec2) -> [f32; 2] {
    let vector = frame_origin(screen);
    // `vector + (new Vector2(4f, 20f) + new Vector2(26f, 28f) / 2f)` (`:52`) -
    // the 4-arg path only; the shielded overload centres on the sheet size
    // instead (`:114`, see `draw_fancy_bar_inner`).
    [
        vector[0] + 4.0 + 26.0 / 2.0,
        vector[1] + 20.0 + 28.0 / 2.0,
    ]
}

/// `BigProgressBarHelper.DrawHealthText` (`:59-70`): the three draw
/// top-lefts `(slash, current, max)`. `anchor` is
/// `area.Center + (0, 1)` (`:62-63`); each pass draws at
/// `point - origin` (`Utils.cs:2655`), with origins `(ws/2, hs/2)`,
/// `(wc, hc/2)` at `anchor.x - 5`, `(0, hm/2)` at `anchor.x + 5`
/// (`:64-69`). `hs/hc/hm` are `MeasureString(text).Y` per pass
/// (`item_text_height`, A09-0386).
pub fn health_text_positions(
    anchor: [f32; 2],
    slash_wh: [f32; 2],
    cur_wh: [f32; 2],
    max_wh: [f32; 2],
) -> ([f32; 2], [f32; 2], [f32; 2]) {
    // `origin: value.MeasureString(text) * 0.5f` (`:65`).
    let slash = [
        anchor[0] - slash_wh[0] / 2.0,
        anchor[1] - slash_wh[1] / 2.0,
    ];
    // `x: vector.X - 5f`, `origin: MeasureString(text) * new Vector2(1f, 0.5f)` (`:67`).
    let current = [anchor[0] - 5.0 - cur_wh[0], anchor[1] - cur_wh[1] / 2.0];
    // `x: vector.X + 5f`, `origin: MeasureString(text) * new Vector2(0f, 0.5f)`
    // (`:69`) — `origin.x == 0`, so the draw left is `anchor.x + 5`.
    let max = [anchor[0] + 5.0, anchor[1] - max_wh[1] / 2.0];
    (slash, current, max)
}

/// `MeasureString(text).Y` for `Fonts/Item_Stack` (`:61`) through
/// `text_wrap::measure_string`: `LineSpacing` floored with the glyph
/// `Padding.Height` (`DynamicSpriteFont.cs:311`; A09-0386); the built-in
/// bitmap fallback draws 8 px glyphs.
fn item_text_height(lookups: &assets::Lookups, text: &str) -> f32 {
    match &lookups.item_font {
        Some(f) => super::text_wrap::measure_string(Some(f), text).1,
        None => 8.0,
    }
}

/// `Utils.DrawBorderStringFourWay` (`Utils.cs:2625-2657`) with the fixed inputs
/// the boss bar uses: scale 1, `borderColor` black, `textColor` white
/// (`:65-69`), through `ui/text.rs`'s shared pass loop. `top_left` is the
/// `point - origin` of `health_text_positions`; the four `hud_item_text` border
/// passes sit at `top_left + FOUR_WAY_RING[..]` and the colour pass on top.
fn draw_border_string_four_way(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    top_left: [f32; 2],
    text: &str,
) {
    draw_border_string(
        r,
        lookups,
        BorderFont::Item,
        top_left[0],
        top_left[1],
        1.0,
        &FOUR_WAY_RING,
        TEXT_COLOR,
        text,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values derived from `BigProgressBarHelper.cs:25-70` /
    // `Utils.cs:961-964, 2625-2657` — never from this code.

    #[test]
    fn bar_rect_matches_the_source_geometry() {
        // `800 - 456/2`, `850 - 22/2` (`Utils.cs:961-964` truncation).
        assert_eq!(
            bar_rect(Vec2::new(1600.0, 900.0)),
            [572.0, 839.0, 456.0, 22.0]
        );
        // Centre `(640, 720 - 50)`.
        assert_eq!(
            bar_rect(Vec2::new(1280.0, 720.0)),
            [412.0, 659.0, 456.0, 22.0]
        );
    }

    #[test]
    fn frame_origin_and_icon_center_match_the_source() {
        // `:47` and `:52` — the icon centre reads the `(26, 28) / 2` literal
        // (Uncertainty 9), giving `+ (17, 34)` over the frame origin.
        assert_eq!(frame_origin(Vec2::new(1600.0, 900.0)), [540.0, 815.0]);
        assert_eq!(icon_center(Vec2::new(1600.0, 900.0)), [557.0, 849.0]);
    }

    #[test]
    fn fill_width_is_an_even_fraction_of_456() {
        assert_eq!(fill_width(1000.0, 1000.0), 456); // full bar
        assert_eq!(fill_width(0.0, 1000.0), 0); // empty bar
        assert_eq!(fill_width(1.0, 3.0), 152); // `(int)(456/3) = 152`, even
        assert_eq!(fill_width(1.0, 8.0), 56); // 57 -> 56 via `% 2` (`:35`)
    }

    #[test]
    fn bar_srcs_are_the_four_ui_boss_bar_rects() {
        assert_eq!(
            bar_srcs(),
            [
                [0.0, 174.0, 516.0, 58.0], // backdrop (`:31`)
                [32.0, 140.0, 2.0, 22.0],  // body: `116 + 24` (`:36-40`)
                [32.0, 82.0, 2.0, 22.0],   // cap: `58 + 24` (`:41-45`)
                [0.0, 0.0, 516.0, 58.0],   // frame (`:51`)
            ]
        );
    }

    /// DW-4.1: the `ShowBossBarHealthText` gate (`BigProgressBarHelper.cs:56-58`)
    /// drops all three strings and nothing else — an off flag leaves the bar,
    /// the frame and the head icon drawing (`:48-52`).
    #[test]
    fn health_texts_gate_on_show_text() {
        // Off: no strings, so `draw_fancy_bar` skips `DrawHealthText` entirely.
        assert_eq!(health_texts(false, 500, 1000), None);
        assert_eq!(health_texts(false, 0, 0), None);
        // On: the three strings of `:64`/`:66`/`:68`.
        assert_eq!(
            health_texts(true, 500, 1000),
            Some(("/", "500".to_string(), "1000".to_string()))
        );
        // Boundary: a full and an empty bar both keep the `current / max` form.
        assert_eq!(
            health_texts(true, 0, 456),
            Some(("/", "0".to_string(), "456".to_string()))
        );
    }

    /// `BigProgressBarHelper.cs:62-63`: `area.Center + (0, 1)` — the anchor the
    /// three origins subtract from.
    #[test]
    fn health_text_anchor_is_the_bar_centre_plus_one() {
        // 1600x900: `(572 + 228, 839 + 11) + (0, 1)`.
        assert_eq!(health_text_anchor(bar_rect(Vec2::new(1600.0, 900.0))), [800.0, 851.0]);
        // 1280x720: `(412 + 228, 659 + 11) + (0, 1)`.
        assert_eq!(health_text_anchor(bar_rect(Vec2::new(1280.0, 720.0))), [640.0, 671.0]);
    }

    #[test]
    fn health_text_positions_match_the_source_origins() {
        // `:64-69`: `800 - 10/2`, `851 - 20/2`; `795 - 30`; `805 - 0`.
        let (slash, current, max) = health_text_positions(
            [800.0, 851.0],
            [10.0, 20.0],
            [30.0, 20.0],
            [30.0, 20.0],
        );
        assert_eq!(slash, [795.0, 841.0]);
        assert_eq!(current, [765.0, 841.0]);
        assert_eq!(max, [805.0, 841.0]);
    }

    #[test]
    fn border_passes_are_the_four_four_way_offsets() {
        // `Utils.cs:2629-2653` — the centre colour pass is the shared
        // `text::draw_border_string`'s own, so the ring carries the four sides.
        assert_eq!(
            FOUR_WAY_RING,
            [
                [-2.0, 0.0],
                [2.0, 0.0],
                [0.0, -2.0],
                [0.0, 2.0],
            ]
        );
    }

    /// A09-0386 / `BigProgressBarHelper.cs:62-75`: each pass of
    /// `DrawHealthText` centres on its own `value.MeasureString(text).Y`
    /// (glyph `Padding.Height` floor, `DynamicSpriteFont.cs:311`), not the
    /// bare 16 px `LineSpacing`: `W` (pad 20) is 20, a `\n` adds a row, empty
    /// text is 0, and the bitmap-only fallback stays 8 px.
    #[test]
    fn a09_0386_boss_bar_text_height_floors_with_padding() {
        let mut f = assets::UiFont {
            line_spacing: 16.0,
            spacing: 0.0,
            fallback: '?',
            glyphs: Default::default(),
        };
        for c in ' '..='~' {
            let pad = if c == 'W' { [0.0, 0.0, 8.0, 20.0] } else { [0.0; 4] };
            f.glyphs.insert(
                c,
                assets::FontGlyph {
                    uv: [0.0; 4],
                    w: 8.0,
                    h: 12.0,
                    pad,
                    kerning: [0.0, 8.0, 0.0],
                    layer: 1,
                },
            );
        }
        let mut lookups = assets::Lookups::default();
        assert_eq!(item_text_height(&lookups, "100"), 8.0);
        lookups.item_font = Some(f);
        assert_eq!(item_text_height(&lookups, "/"), 16.0);
        assert_eq!(item_text_height(&lookups, "100"), 16.0);
        assert_eq!(item_text_height(&lookups, "W"), 20.0);
        assert_eq!(item_text_height(&lookups, "W\n1"), 32.0);
        assert_eq!(item_text_height(&lookups, ""), 0.0);
    }

    // ---- The `BigProgressBarSystem` selection witnesses (BUG-32) ----------

    fn npc(kind: NpcKind) -> Npc {
        Npc::new(kind, 0.0, 0.0, 1, 0.0)
    }

    fn at(kind: NpcKind, x: f32, y: f32) -> Npc {
        Npc::new(kind, x, y, 1, 0.0)
    }

    /// The tests' default env: no expert / good-world, no shields, and the
    /// local player standing in all four tower zones (the pillar bars' gate,
    /// `LunarPillarBigProgessBar.cs:28-31`) so the head-table checks see the
    /// bars; `pillar_bar_carries_its_shield` re-tests the gate off.
    fn env() -> BossBarEnv {
        BossBarEnv {
            tower_zones: [true; 4],
            ..BossBarEnv::default()
        }
    }

    /// The one-NPC selection at the 1600x900 tracking rect (screen top-left
    /// 0,0 inflated 5000 → x/y in -5000..6600 / -5000..5900).
    fn select_one(n: &Npc) -> Option<BossBar> {
        select_boss(
            std::slice::from_ref(n),
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
    }

    fn select_one_env(n: &Npc, env: &BossBarEnv) -> Option<BossBar> {
        select_boss(
            std::slice::from_ref(n),
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            env,
        )
    }

    /// BUG-32: every boss in `_bossBarsByNpcNetId` / `BossHeadTextures` draws
    /// a bar with its own `NPC_Head_Boss_N` sheet, not just King Slime.
    #[test]
    fn every_boss_reaches_its_vanilla_bar_and_head() {
        for (kind, head) in [
            // CommonBossBigProgressBar (`CommonBossBigProgressBar.cs:11-36`).
            (NpcKind::KingSlime, 7),
            (NpcKind::EyeOfCthulhu, 0),
            (NpcKind::QueenBee, 14),
            (NpcKind::SkeletronHead, 19),
            (NpcKind::WallOfFlesh, 22),
            (NpcKind::TheDestroyer, 25),
            (NpcKind::SkeletronPrime, 18),
            (NpcKind::Plantera, 11),
            (NpcKind::DukeFishron, 4),
            (NpcKind::EmpressOfLight, 37),
            (NpcKind::QueenSlimeBoss, 38),
            (NpcKind::AncientCultist, 24),
            // The event bosses with head rows but no special bar.
            (NpcKind::MourningWood, 10),
            (NpcKind::Pumpking, 13),
            (NpcKind::Everscream, 3),
            (NpcKind::IceQueen, 6),
            (NpcKind::SantaNK1, 17),
            (NpcKind::DD2DarkMage, 32),
            (NpcKind::DD2DarkMageT3, 32),
            (NpcKind::DD2OgreT2, 33),
            (NpcKind::DD2OgreT3, 33),
            (NpcKind::DD2Betsy, 34),
            // The special bars' fixed head indices.
            (NpcKind::EaterOfWorldsHead, 2),
            (NpcKind::BrainOfCthulhu, 23),
            (NpcKind::Golem, 5),
            (NpcKind::GolemHead, 5),
            (NpcKind::Retinazer, 15),
            (NpcKind::Spazmatism, 20),
            (NpcKind::MoonLordHead, 8),
            (NpcKind::MoonLordHand, 8),
            (NpcKind::FlyingDutchman, 26),
            (NpcKind::MartianSaucerCore, 9),
            (NpcKind::Deerclops, 39),
            (NpcKind::SolarTower, 27),
            (NpcKind::VortexTower, 28),
            (NpcKind::NebulaTower, 29),
            (NpcKind::StardustTower, 30),
        ] {
            let bar = select_one(&npc(kind))
                .unwrap_or_else(|| panic!("{kind:?} must show a boss bar"));
            assert_eq!(bar.head_index, head, "{kind:?}");
        }
        // The core alone is valid only outside the `localAI[3] == 0` bad-AI
        // state (`MoonLordProgressBar.cs:60-63`) — the port's
        // `moon_spawn_latch` latch (`NPC.cs:41163-41168`).
        let mut core = npc(NpcKind::MoonLordCore);
        assert!(select_one(&core).is_none());
        core.moon_spawn_latch = true;
        assert_eq!(select_one(&core).unwrap().head_index, 8);
    }

    /// The common bar's health is the aimed NPC's live/max pair.
    #[test]
    fn common_bars_use_the_boss_life() {
        let mut king = npc(NpcKind::KingSlime);
        king.hp = 1234;
        let bar = select_one(&king).unwrap();
        assert_eq!((bar.life_current, bar.life_max), (1234, 2000));
    }

    /// `TryFindingNPCToTrack` (`BigProgressBarSystem.cs:102-119`): the nearest
    /// valid boss wins; a nearer non-boss is skipped.
    #[test]
    fn selection_is_the_nearest_valid_boss() {
        let zombie = at(NpcKind::Zombie, 10.0, 0.0);
        let king = at(NpcKind::KingSlime, 100.0, 0.0);
        let eye = at(NpcKind::EyeOfCthulhu, 200.0, 0.0);
        let npcs = vec![zombie, king, eye];
        let bar = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .expect("the King Slime is the nearest valid boss");
        assert_eq!(bar.head_index, 7);
        assert_eq!(bar.life_max, 2000);
    }

    /// The 5000 px inflated screen rect is the C# acquisition gate.
    #[test]
    fn boss_outside_the_inflated_screen_rect_is_not_tracked() {
        assert!(select_one(&at(NpcKind::KingSlime, 7000.0, 0.0)).is_none());
        assert!(select_one(&at(NpcKind::KingSlime, 6000.0, 0.0)).is_some());
    }

    /// `NeverValidProgressBar` (`BigProgressBarSystem.cs:78-145`) and the
    /// non-boss parts must not track.
    #[test]
    fn never_valid_and_part_kinds_draw_no_bar() {
        for kind in [
            NpcKind::GolemHeadFree,
            NpcKind::DD2EterniaCrystal,
            NpcKind::DD2LanePortal,
            NpcKind::CultistBossClone,
            NpcKind::DungeonGuardian,
            NpcKind::SkeletronHand,
            NpcKind::TheDestroyerBody,
            NpcKind::TheDestroyerTail,
            NpcKind::WallOfFleshEye,
            NpcKind::Hungry,
            NpcKind::Creeper,
            NpcKind::MartianSaucerTurret,
            NpcKind::MartianSaucerCannon,
            NpcKind::FlyingDutchmanCannon,
            NpcKind::Zombie,
            NpcKind::Slime,
        ] {
            assert!(select_one(&npc(kind)).is_none(), "{kind:?}");
        }
    }

    /// `EaterOfWorldsProgressBar.cs:28-40`: all 13/14/15 segments share a
    /// stable `body.lifeMax * (GetEaterOfWorldsSegmentsCount() + 2)` pool.
    #[test]
    fn eater_of_worlds_sums_the_segments() {
        let mut head = at(NpcKind::EaterOfWorldsHead, 0.0, 0.0);
        let mut body = at(NpcKind::EaterOfWorldsBody, 10.0, 0.0);
        let mut tail = at(NpcKind::EaterOfWorldsTail, 20.0, 0.0);
        head.hp = 100;
        body.hp = 80;
        tail.hp = 50;
        let npcs = vec![head, body, tail];
        let classic = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        // 150 HP body * (65 + 2) = 10050 (`NPC.cs:51533-51540`).
        assert_eq!((classic.life_current, classic.life_max, classic.head_index), (230, 10050, 2));
        let expert = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &BossBarEnv {
                expert: true,
                ..env()
            },
        )
        .unwrap();
        // 150 * (70 + 2) = 10800.
        assert_eq!(expert.life_max, 10800);
    }

    /// `TwinsBigProgressBar.cs:22-36`: both eyes share one bar.
    #[test]
    fn twins_share_one_bar() {
        let mut ret = at(NpcKind::Retinazer, 0.0, 0.0);
        let mut spaz = at(NpcKind::Spazmatism, 10.0, 0.0);
        ret.hp = 12000;
        spaz.hp = 13000;
        let npcs = vec![ret.clone(), spaz];
        let bar = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        // 20000 + 23000 max; head 15 while Retinazer is below ai0 3.
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (25000, 43000, 15));
        // Retinazer's phase-3 head (`NPC.cs:7614-7619`).
        ret.ai[0] = 3.0;
        assert_eq!(select_one(&ret).unwrap().head_index, 16);
        // Spazmatism's phase-3 head (`NPC.cs:7620-7625`).
        let mut spaz = npc(NpcKind::Spazmatism);
        spaz.ai[0] = 3.0;
        assert_eq!(select_one(&spaz).unwrap().head_index, 21);
    }

    /// `BrainOfCthuluBigProgressBar.cs:28-42`: brain + every creeper.
    #[test]
    fn brain_bar_includes_the_creepers() {
        let mut brain = at(NpcKind::BrainOfCthulhu, 0.0, 0.0);
        let mut a = at(NpcKind::Creeper, 10.0, 0.0);
        let mut b = at(NpcKind::Creeper, 20.0, 0.0);
        brain.hp = 1000;
        a.hp = 70;
        b.hp = 30;
        let npcs = vec![brain.clone(), a, b];
        let bar = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        // 1250 + 100 * 20 = 3250 (`NPC.cs:51542-51549`).
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (1100, 3250, 23));
        // getGoodWorld: 40 creepers → 5250.
        let good = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &BossBarEnv {
                get_good_world: true,
                ..env()
            },
        )
        .unwrap();
        assert_eq!(good.life_max, 5250);
    }

    /// c2384 / `BrainOfCthuluBigProgressBar.cs:29-31`: the max pool is the
    /// SCALED reference creeper (`SetDefaults(267, nPC.GetMatchingSpawnParams())`,
    /// `NPC.cs:18180-18190`; tweak `:18300-18303`), never the raw 100: Expert
    /// 100 * 2.0 * 0.85 = 170, Master 100 * 3.0 * 0.85 * 0.85 = 216.75 → 217
    /// (banker's round). The aimed brain carries the spawn-scaled `difficulty`.
    #[test]
    fn brain_bar_creeper_pool_is_the_scaled_reference() {
        let mut brain = at(NpcKind::BrainOfCthulhu, 0.0, 0.0);
        brain.hp = 2125; // 1250 * 2.0 * 0.85 (Expert brain)
        brain.max_hp = 2125;
        brain.difficulty = crate::npc_scaling::EXPERT;
        let npcs = vec![brain.clone()];
        let expert = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &BossBarEnv {
                expert: true,
                ..env()
            },
        )
        .unwrap();
        assert_eq!(expert.life_max, 2125 + 170 * 20);

        brain.hp = 2709; // 1250 * 3.0 * 0.85 * 0.85 -> 2709.375 → 2709
        brain.max_hp = 2709;
        brain.difficulty = crate::npc_scaling::MASTER;
        let npcs = vec![brain];
        let master = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &BossBarEnv {
                expert: true,
                ..env()
            },
        )
        .unwrap();
        assert_eq!(master.life_max, 2709 + 217 * 20);
    }

    /// `GolemHeadProgressBar.cs:31-45`: body 245 + head 246.
    #[test]
    fn golem_bar_merges_body_and_head() {
        let mut body = at(NpcKind::Golem, 0.0, 0.0);
        let mut head = at(NpcKind::GolemHead, 10.0, 0.0);
        body.hp = 10000;
        head.hp = 20000;
        let npcs = vec![body, head];
        let bar = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        // 15000 + 25000 max; `BossHeadTextures[246]` = 5.
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (30000, 40000, 5));
        // The free head is `NeverValidProgressBar` (249).
        assert!(select_one(&npc(NpcKind::GolemHeadFree)).is_none());
    }

    /// `MoonLordProgressBar.cs:31-67`: head + core + two hands, with the
    /// bad-AI parts excluded.
    #[test]
    fn moon_lord_bar_merges_the_valid_parts() {
        let mut head = at(NpcKind::MoonLordHead, 0.0, 0.0);
        let mut core = at(NpcKind::MoonLordCore, 10.0, 0.0);
        let mut hand_a = at(NpcKind::MoonLordHand, 20.0, 0.0);
        let mut hand_b = at(NpcKind::MoonLordHand, 30.0, 0.0);
        head.hp = 45000;
        core.hp = 50000;
        hand_a.hp = 25000;
        hand_b.hp = 25000;
        // `localAI[3]` nonzero keeps the core valid (`MoonLordProgressBar.cs:60-63`);
        // the port's sim arm is the `moon_spawn_latch` one-shot latch.
        core.moon_spawn_latch = true;
        let npcs = vec![head, core.clone(), hand_a, hand_b];
        let bar = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        // 50000 + 45000 + 2 * 25000; head `BossHeadTextures[396]` = 8.
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (145000, 145000, 8));
        // The core's bad-AI state drops it from the pool (`:52-67`).
        let mut bad_core = core;
        bad_core.hp = 40000;
        bad_core.ai[0] = 2.0;
        let npcs = vec![bad_core, npc(NpcKind::MoonLordHead)];
        let bar = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        assert_eq!(bar.life_current, 45000);
        assert_eq!(bar.life_max, 145000);
    }

    /// `PirateShipBigProgressBar.cs:35-51` and
    /// `MartianSaucerBigProgressBar.cs:37-56`.
    #[test]
    fn ship_and_saucer_bars_aggregate_their_parts() {
        let mut ship = at(NpcKind::FlyingDutchman, 0.0, 0.0);
        let mut cannon_a = at(NpcKind::FlyingDutchmanCannon, 10.0, 0.0);
        let mut cannon_b = at(NpcKind::FlyingDutchmanCannon, 20.0, 0.0);
        // An unlinked/extra 492 (no ship uid) is NOT in the ship's
        // `ai[0..4]` cannon list and must not count (`:40-51`).
        let mut stray = at(NpcKind::FlyingDutchmanCannon, 30.0, 0.0);
        ship.uid = 1;
        ship.hp = 50;
        cannon_a.carrier_uid = 1;
        cannon_a.hp = 1500;
        cannon_b.carrier_uid = 1;
        cannon_b.hp = 1000;
        stray.hp = 500;
        let npcs = vec![ship, cannon_a, cannon_b, stray];
        let bar = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        // 2000 * 4 max, only the two linked cannons in current (the ship's
        // own life and the stray cannon are not in the bar).
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (2500, 8000, 26));

        let mut core = at(NpcKind::MartianSaucerCore, 0.0, 0.0);
        let mut turret = at(NpcKind::MartianSaucerTurret, 10.0, 0.0);
        let mut cannon = at(NpcKind::MartianSaucerCannon, 20.0, 0.0);
        core.hp = 9000;
        turret.hp = 4000;
        cannon.hp = 3000;
        let npcs = vec![core.clone(), turret, cannon];
        let classic = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        // 3500 * 2 + 5000 * 2 = 17000; the core is excluded in classic.
        assert_eq!(
            (classic.life_current, classic.life_max, classic.head_index),
            (7000, 17000, 9)
        );
        let expert = select_boss(
            &npcs,
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &BossBarEnv {
                expert: true,
                ..env()
            },
        )
        .unwrap();
        // 10000 + 17000 max; the core's 9000 joins the current.
        assert_eq!((expert.life_current, expert.life_max), (16000, 27000));
    }

    /// `LunarPillarBigProgessBar.cs:32-41`: the shield pair rides the
    /// 7-arg overload; `ai[2] == 1` invalidates the bar.
    #[test]
    fn pillar_bar_carries_its_shield() {
        let mut solar = npc(NpcKind::SolarTower);
        solar.hp = 12000;
        let bar = select_one_env(
            &solar,
            &BossBarEnv {
                tower_shields: [(40, 50), (0, 50), (0, 50), (0, 50)],
                ..env()
            },
        )
        .unwrap();
        assert_eq!((bar.head_index, bar.life_current, bar.life_max), (27, 12000, 20000));
        assert_eq!(bar.shield(), Some((40.0, 50.0)));
        // `:28-31`: `IsPlayerInCombatArea()` — the bar needs the local
        // player's OWN tower zone; another pillar's zone (or none) refuses.
        let vortex_zone = BossBarEnv {
            tower_zones: [false, true, false, false],
            ..env()
        };
        assert!(select_one_env(&solar, &vortex_zone).is_none());
        let no_zone = BossBarEnv {
            tower_zones: [false; 4],
            ..env()
        };
        assert!(select_one_env(&solar, &no_zone).is_none());
        solar.ai[2] = 1.0;
        assert!(select_one(&solar).is_none());
    }

    /// `NPC.IsDeerclopsHostile` (`NPC.cs:44487-44509`): states 6/7/8 must be
    /// inside the 960 px inflated screen rect.
    #[test]
    fn deerclops_leaving_states_must_stay_on_screen() {
        let mut leaving = at(NpcKind::Deerclops, 3000.0, 0.0);
        leaving.ai[0] = 6.0;
        // The 5000 rect reaches x 6600, the 960 rect only 2560.
        assert!(select_one(&leaving).is_none());
        leaving.ai[0] = 0.0;
        assert!(select_one(&leaving).is_some());
        let head = select_one(&npc(NpcKind::Deerclops)).unwrap();
        assert_eq!(head.head_index, 39);
    }

    /// `NPC.GetBossHeadTextureIndex`'s state overrides still reach the common
    /// bar (`NPC.cs:7591-7640`).
    #[test]
    fn common_bar_heads_follow_the_boss_state() {
        let mut eye = npc(NpcKind::EyeOfCthulhu);
        assert_eq!(select_one(&eye).unwrap().head_index, 0);
        eye.ai[0] = 2.0;
        assert_eq!(select_one(&eye).unwrap().head_index, 1);

        let mut plantera = npc(NpcKind::Plantera);
        assert_eq!(select_one(&plantera).unwrap().head_index, 11);
        plantera.hp = plantera.max_hp / 2;
        assert_eq!(select_one(&plantera).unwrap().head_index, 12);

        // The cultist's clone swap hides the head → no common bar
        // (`NPC.cs:7626-7637`).
        let mut cultist = npc(NpcKind::AncientCultist);
        assert_eq!(select_one(&cultist).unwrap().head_index, 24);
        cultist.ai[0] = 5.0;
        cultist.alpha = 255;
        assert!(select_one(&cultist).is_none());
    }

    /// The shielded overload's two rows (`BigProgressBarHelper.cs:102-111`).
    #[test]
    fn shield_srcs_are_the_two_shield_rows() {
        assert_eq!(
            shield_srcs(),
            [
                [32.0, 314.0, 2.0, 22.0], // `Frame(1, 6, 0, 5)` + `p2`
                [32.0, 256.0, 2.0, 22.0], // `Frame(1, 6, 0, 4)` + `p2`
            ]
        );
    }

    /// The parked selection is the only channel the fixed `draw_hud` seam has
    /// for the head index / shield pair.
    #[test]
    fn selected_record_round_trips() {
        set_selected(None);
        assert_eq!(selected(), None);
        let bar = BossBar {
            head_index: 39,
            life_current: 100,
            life_max: 200,
            shield_current: 5.0,
            shield_max: 50.0,
        };
        set_selected(Some(bar));
        assert_eq!(selected(), Some(bar));
        assert_eq!(bar.shield(), Some((5.0, 50.0)));
        assert_eq!(BossBar::plain(7, 1, 2).shield(), None);
        set_selected(None);
    }

    // ---- c2385: scaled reference dummies for absent aggregate pieces -------

    /// c2385 / `MoonLordProgressBar.cs:33-40`, `GolemHeadProgressBar.cs:33-36`,
    /// `EaterOfWorldsProgressBar.cs:31-33`, `PirateShipBigProgressBar.cs:37-38`,
    /// `MartianSaucerBigProgressBar.cs:39-47`: every aggregate bar builds its
    /// max from `_referenceDummy.SetDefaults(kind, nPC.GetMatchingSpawnParams())`
    /// — a SCALED lifeMax — so an absent/dead part kind must not fall back to
    /// the Classic `NpcKind::max_hp()`. Expert expected values (the per-type
    /// tweaks `NPC.cs:18227-18522` are `num2` 0.75 for 245/246/396/397/398,
    /// 0.85 for 393/394/395/492, 0.7 for 13-15; `ScaleStats_ByDifficulty`
    /// multiplies by Expert's 2.0 first):
    /// - 245 Golem 15000*2*0.75 = 22500; 246 GolemHead 25000*2*0.75 = 37500;
    /// - 14 EoW body 150*2*0.7 = 210; * (70 + 2) = 15120;
    /// - 398 core 50000*2*0.75 = 75000; 396 head 45000*2*0.75 = 67500;
    ///   397 hand 25000*2*0.75 = 37500 (twice);
    /// - 492 cannon 2000*2*0.85 = 3400; * 4 = 13600;
    /// - 395 core 10000*2*0.85 = 17000; 394 cannon 3500*2*0.85 = 5950 (twice);
    ///   393 turret 5000*2*0.85 = 8500 (twice).
    #[test]
    fn c2385_absent_parts_use_the_scaled_reference_max() {
        let expert = BossBarEnv {
            expert: true,
            ..env()
        };

        // Golem body alive, head gone.
        let mut golem = at(NpcKind::Golem, 0.0, 0.0);
        golem.hp = 22500;
        golem.max_hp = 22500;
        golem.difficulty = crate::npc_scaling::EXPERT;
        let bar = select_one_env(&golem, &expert).unwrap();
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (22500, 60000, 5));

        // Eater of Worlds: only the head is left, body absent.
        let mut eow_head = at(NpcKind::EaterOfWorldsHead, 0.0, 0.0);
        eow_head.hp = 200;
        eow_head.difficulty = crate::npc_scaling::EXPERT;
        let bar = select_one_env(&eow_head, &expert).unwrap();
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (200, 15120, 2));

        // Moon Lord: only the head is left; core and hands are derived.
        let mut ml_head = at(NpcKind::MoonLordHead, 0.0, 0.0);
        ml_head.hp = 67500;
        ml_head.max_hp = 67500;
        ml_head.difficulty = crate::npc_scaling::EXPERT;
        let bar = select_one_env(&ml_head, &expert).unwrap();
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (67500, 217500, 8));

        // Pirate ship: the ship is alive but no cannon exists.
        let mut ship = at(NpcKind::FlyingDutchman, 0.0, 0.0);
        ship.hp = 3400;
        ship.max_hp = 3400;
        ship.difficulty = crate::npc_scaling::EXPERT;
        let bar = select_one_env(&ship, &expert).unwrap();
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (0, 13600, 26));

        // Martian saucer: only the core is left.
        let mut core = at(NpcKind::MartianSaucerCore, 0.0, 0.0);
        core.hp = 17000;
        core.max_hp = 17000;
        core.difficulty = crate::npc_scaling::EXPERT;
        let bar = select_one_env(&core, &expert).unwrap();
        assert_eq!((bar.life_current, bar.life_max, bar.head_index), (17000, 45900, 9));
    }

    // ---- c2383: stable-uid latch + TryFindingAnother* redirects ------------

    fn with_uid(mut n: Npc, uid: u32) -> Npc {
        n.uid = uid;
        n
    }

    /// c2383 / `PirateShipBigProgressBar.cs:27-35`,
    /// `MartianSaucerBigProgressBar.cs:29-37`,
    /// `MoonLordProgressBar.cs:27-31`: `ValidateAndCollectNecessaryInfo`
    /// rewrites `info.npcIndexToAimAt` via `TryFindingAnother*Piece`, and
    /// `TryTracking` stores that rewritten index in `_info` (`:132-147`).
    /// The port must propagate the redirect too.
    #[test]
    fn c2383_select_propagates_try_finding_another_redirect() {
        // A cannon nearer than its ship still aims at the ship slot.
        let cannon = at(NpcKind::FlyingDutchmanCannon, 10.0, 0.0);
        let ship = at(NpcKind::FlyingDutchman, 500.0, 0.0);
        let npcs = vec![cannon, ship];
        let (index, bar) = select_boss_index(&npcs, (0.0, 0.0), [0.0, 0.0], [1600.0, 900.0], &env())
            .expect("the cannon redirects to the ship");
        assert_eq!((index, bar.head_index), (1, 26));
        // The positional index form returns the same rewritten slot.
        assert_eq!(
            bar_for_npc_index_tracked(&npcs, 0, [0.0, 0.0], [1600.0, 900.0], &env())
                .map(|(i, b)| (i, b.head_index)),
            Some((1, 26))
        );

        // A turret nearer than its saucer core redirects to the core slot.
        let turret = at(NpcKind::MartianSaucerTurret, 10.0, 0.0);
        let core = at(NpcKind::MartianSaucerCore, 500.0, 0.0);
        let npcs = vec![turret, core];
        let (index, bar) = select_boss_index(&npcs, (0.0, 0.0), [0.0, 0.0], [1600.0, 900.0], &env())
            .expect("the turret redirects to the core");
        assert_eq!((index, bar.head_index), (1, 9));

        // A bad-AI Moon Lord core redirects to the valid head; the latch
        // stores the rewritten piece's stable uid.
        let mut bad_core = at(NpcKind::MoonLordCore, 10.0, 0.0);
        bad_core.hp = 40000;
        bad_core.moon_spawn_latch = true;
        bad_core.ai[0] = 2.0; // `IsInBadAI` (`MoonLordProgressBar.cs:54-69`).
        let bad_core = with_uid(bad_core, 11);
        let mut head = at(NpcKind::MoonLordHead, 500.0, 0.0);
        head.hp = 45000;
        let head = with_uid(head, 12);
        let npcs = vec![bad_core, head];
        let (index, bar) = select_boss_index(&npcs, (0.0, 0.0), [0.0, 0.0], [1600.0, 900.0], &env())
            .expect("the core redirects to the head");
        assert_eq!((index, bar.head_index), (1, 8));
        let (latch, bar) =
            select_boss_latch(&npcs, (0.0, 0.0), [0.0, 0.0], [1600.0, 900.0], &env())
                .expect("the latch aims at the rewritten head");
        assert_eq!((latch.uid, bar.head_index), (12, 8));
    }

    /// c2383: the C# `npcIndexToAimAt` is a fixed `Main.npc` slot
    /// (`BigProgressBarSystem.cs:132-135`); the port's `App::npcs` compacts on
    /// death, so the latch resolves a stable `Npc.uid` instead of a positional
    /// index, and a vanished aimed uid re-validates through the latched class's
    /// `TryFindingAnother*Piece` (or refuses for classes without one).
    #[test]
    fn c2383_latch_resolves_uid_after_compaction_and_follows_redirect() {
        // Nearest valid boss is King Slime (uid 2, slot 1).
        let zombie = with_uid(at(NpcKind::Zombie, 10.0, 0.0), 1);
        let mut king = at(NpcKind::KingSlime, 100.0, 0.0);
        king.hp = 1500;
        let king = with_uid(king, 2);
        let mut eye = at(NpcKind::EyeOfCthulhu, 200.0, 0.0);
        eye.hp = 1000;
        let eye = with_uid(eye, 3);
        let roster = vec![zombie, king, eye];
        let (latch, bar) =
            select_boss_latch(&roster, (0.0, 0.0), [0.0, 0.0], [1600.0, 900.0], &env()).unwrap();
        assert_eq!((latch.uid, latch.class, bar.head_index), (2, BarClass::Common, 7));

        // Retain compacts the roster: King Slime moves from slot 1 to slot 0.
        // The uid latch follows it (a positional index 1 would now hit the Eye).
        let mut compacted_king = at(NpcKind::KingSlime, 100.0, 0.0);
        compacted_king.uid = 2;
        compacted_king.hp = 1500;
        let mut compacted_eye = at(NpcKind::EyeOfCthulhu, 200.0, 0.0);
        compacted_eye.uid = 3;
        compacted_eye.hp = 1000;
        let compacted_king = vec![compacted_king, compacted_eye];
        let (next, bar) = bar_for_latch(
            &compacted_king,
            &latch,
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        assert_eq!((next.uid, bar.head_index, bar.life_current), (2, 7, 1500));
        // The stale positional slot 1 would have resolved the Eye instead.
        assert_eq!(
            bar_for_npc_index(&compacted_king, 1, [0.0, 0.0], [1600.0, 900.0], &env())
                .map(|b| b.head_index),
            Some(0)
        );

        // A vanished Golem body uid falls through `TryFindingAnotherGolemPiece`
        // (`GolemHeadProgressBar.cs:28-31`, `:58-70`) to the live head and the
        // latch rewrites to the head's uid.
        let mut body = at(NpcKind::Golem, 10.0, 0.0);
        body.hp = 15000;
        let body = with_uid(body, 10);
        let mut head = at(NpcKind::GolemHead, 500.0, 0.0);
        head.hp = 25000;
        let head = with_uid(head, 11);
        let roster = vec![body, head.clone()];
        let (latch, _) =
            select_boss_latch(&roster, (0.0, 0.0), [0.0, 0.0], [1600.0, 900.0], &env()).unwrap();
        assert_eq!(latch.uid, 10);
        let compacted = vec![head];
        let (next, bar) = bar_for_latch(&compacted, &latch, [0.0, 0.0], [1600.0, 900.0], &env())
            .expect("the Golem class finds the head");
        assert_eq!((next.uid, bar.head_index, bar.life_current, bar.life_max), (11, 5, 25000, 40000));

        // CommonBossBigProgressBar has no TryFindingAnother*Piece
        // (`CommonBossBigProgressBar.cs:18-22`): a vanished aimed uid refuses.
        let king = with_uid(at(NpcKind::KingSlime, 0.0, 0.0), 20);
        let (latch, _) = select_boss_latch(
            std::slice::from_ref(&king),
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .unwrap();
        let other = with_uid(at(NpcKind::KingSlime, 0.0, 0.0), 21);
        assert!(bar_for_latch(
            std::slice::from_ref(&other),
            &latch,
            [0.0, 0.0],
            [1600.0, 900.0],
            &env()
        )
        .is_none());
    }

    // ---- c2382: C# tracking rect origin ------------------------------------

    /// c2382 / `BigProgressBarSystem.cs:104-105`, `Main.cs:63733`,
    /// `Main.cs:64278-64281`, `Graphics/Camera.cs:10`: `Main.screenPosition`
    /// is the camera centre minus half the UNSCALED screen (PlayerFocus +
    /// camera offsets - `Camera.UnscaledSize * 0.5`), with no zoom factor, and
    /// the Rectangle ctor truncates the components.
    #[test]
    fn c2382_main_screen_position_is_the_unzoomed_origin() {
        assert_eq!(
            main_screen_position(Vec2::new(1003.7, 500.9), Vec2::new(1600.0, 900.0)),
            [203.0, 50.0]
        );
        assert_eq!(
            main_screen_position(Vec2::new(800.0, 450.0), Vec2::new(1600.0, 900.0)),
            [0.0, 0.0]
        );
        // At zoom 2 the old `camera - screen / (2 * zoom)` origin would have
        // been 603.7 / 275.9, not the C# 203 / 50.
        assert_ne!(
            main_screen_position(Vec2::new(1003.7, 500.9), Vec2::new(1600.0, 900.0)),
            [603.0, 275.0]
        );
    }

    // ---- A08-0088 / A08-0089 / A08-0267 (M402) ------------------------------

    /// A08-0088 — `BigProgressBarSystem.TryTracking(npcIndex)`
    /// (`BigProgressBarSystem.cs:121-149`, called from `Player.OnHit`,
    /// `Player.cs:6914-6917`): a valid hit target replaces the latch even when
    /// it is outside the 5000 px rect and a nearer valid boss is latched; a
    /// refused target reports `None` (caller keeps the old latch).
    #[test]
    fn a08_0088_try_tracking_switches_to_hit_boss() {
        let _ = take_track_requests();
        let mut king = at(NpcKind::KingSlime, 0.0, 0.0);
        king.hp = 1500;
        let king = with_uid(king, 1);
        let mut eye = at(NpcKind::EyeOfCthulhu, 8000.0, 0.0);
        eye.hp = 1000;
        let eye = with_uid(eye, 2);
        let zombie = with_uid(at(NpcKind::Zombie, 10.0, 0.0), 3);
        let npcs = vec![king, eye, zombie];
        // The normal scan latches the nearer King Slime.
        let (latch, bar) =
            select_boss_latch(&npcs, (0.0, 0.0), [0.0, 0.0], [1600.0, 900.0], &env()).unwrap();
        assert_eq!((latch.uid(), bar.head_index), (1, 7));
        // TryTracking(1) — the Eye is outside the 5000 rect, still valid.
        let (hit_latch, hit_bar) =
            try_tracking(&npcs, 1, [0.0, 0.0], [1600.0, 900.0], &env()).unwrap();
        assert_eq!((hit_latch.uid(), hit_bar.head_index, hit_bar.life_current), (2, 0, 1000));
        // TryTracking on a non-boss refuses and changes nothing.
        assert!(try_tracking(&npcs, 2, [0.0, 0.0], [1600.0, 900.0], &env()).is_none());
        // The hit queue: uid 0 (unassigned) is dropped, others stay in order.
        request_tracking(0);
        request_tracking(2);
        request_tracking(99);
        assert_eq!(take_track_requests(), vec![2, 99]);
        assert!(take_track_requests().is_empty());
    }

    /// A08-0088 — `TryTracking` stores the rewritable
    /// `info.npcIndexToAimAt` (`BigProgressBarSystem.cs:132-147`): hitting a
    /// pirate ship cannon validates through `PirateShipBigProgressBar` and
    /// latches the ship slot (`TryFindingAnotherPirateShipPiece`).
    #[test]
    fn a08_0088_try_tracking_propagates_redirect() {
        let cannon = with_uid(at(NpcKind::FlyingDutchmanCannon, 10.0, 0.0), 5);
        let ship = with_uid(at(NpcKind::FlyingDutchman, 500.0, 0.0), 6);
        let npcs = vec![cannon, ship];
        let (latch, bar) = try_tracking(&npcs, 0, [0.0, 0.0], [1600.0, 900.0], &env()).unwrap();
        assert_eq!((latch.uid(), bar.head_index), (6, 26));
    }

    /// A08-0089 — `BigProgressBarSystem.Update` re-validates the latched
    /// `_currentBar` (`:87-91`); a vanished aimed uid still runs that class's
    /// `TryFindingAnother*Piece` (`EaterOfWorldsProgressBar.cs:24-28`,
    /// `:56-68`) instead of dropping the bar for a frame.
    #[test]
    fn a08_0089_vanished_aimed_uid_redirects_through_latched_class() {
        let mut head = at(NpcKind::EaterOfWorldsHead, 0.0, 0.0);
        head.hp = 100;
        let head = with_uid(head, 10);
        let mut body = at(NpcKind::EaterOfWorldsBody, 50.0, 0.0);
        body.hp = 80;
        let body = with_uid(body, 11);
        let roster = vec![head, body.clone()];
        let (latch, _) =
            select_boss_latch(&roster, (0.0, 0.0), [0.0, 0.0], [1600.0, 900.0], &env()).unwrap();
        assert_eq!(latch.uid(), 10);
        // The aimed head vanished (compacted roster): the body is found.
        let (next, bar) = bar_for_latch(
            std::slice::from_ref(&body),
            &latch,
            [0.0, 0.0],
            [1600.0, 900.0],
            &env(),
        )
        .expect("EaterOfWorlds class redirects to the live body");
        assert_eq!((next.uid(), bar.head_index, bar.life_current), (11, 2, 80));
    }

    /// A08-0267 — `TryFindingNPCToTrack`'s rect is
    /// `Main.screenWidth/Height` under `PlayerInput.SetZoom_UI`
    /// (`BigProgressBarSystem.cs:104-105`, `PlayerInput.cs:2537-2540`): the
    /// logical `ui_screen` size, not the physical backbuffer.
    #[test]
    fn a08_0267_tracking_rect_uses_ui_scaled_screen_size() {
        let king = at(NpcKind::KingSlime, 6000.0, 0.0);
        // Physical 1600x900 → right edge 6600: inside; logical 800x450 (UIScale
        // 2) → right edge 5800: outside.
        assert!(select_boss(
            std::slice::from_ref(&king),
            (0.0, 0.0),
            [0.0, 0.0],
            [1600.0, 900.0],
            &env()
        )
        .is_some());
        assert!(select_boss(
            std::slice::from_ref(&king),
            (0.0, 0.0),
            [0.0, 0.0],
            [800.0, 450.0],
            &env()
        )
        .is_none());
    }
}
