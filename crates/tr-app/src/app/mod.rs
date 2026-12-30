//! The App — the port of `Terraria.Main`'s instance state (the C# statics,
//! one struct) plus the `main` bootstrap that builds it: the world load, the
//! atlas and the starting entities. The remaining `impl App` glue that has
//! no submodule of its own lives here too: the sim delegates, the
//! front-screen openers and the keyboard tails. The winit event loop is
//! `loop.rs`, the frame orchestrator `frame.rs`. (A7: extracted from
//! `main.rs`.)

pub(crate) mod achievement_hooks;
pub(crate) mod capture_driver;
pub(crate) mod capture_entities;
pub(crate) mod capture_render;
pub(crate) mod clicks;
pub(crate) mod equip_swap;
pub(crate) mod filters;
pub(crate) mod flow;
pub(crate) mod frame;
pub(crate) mod journey_clicks;
pub(crate) mod layer_targets;
mod r#loop;
pub(crate) mod net_npc_sync;
pub(crate) mod net_apply;
pub(crate) mod net_player_sync;
pub(crate) mod netglue;
pub(crate) mod netmodules;
pub(crate) mod net_proj_sync;
pub(crate) mod rng;
pub(crate) mod saveglue;
pub(crate) mod session;
pub(crate) mod settings_ui;
pub(crate) mod worldgen_job;

// The RNG helpers live in `frame` with their main consumer, but the world
// simulation and the sky reach them through the app root.
pub(crate) use frame::next_rand;
pub(crate) use rng::{NamedRngs, RngKey};

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use glam::Vec2;
use tr_core::framing;
use tr_core::lighting::{LightMap, LightMode};
use tr_core::liquid::LiquidSystem;
use tr_core::tiledata as td;
use tr_core::{TILE_PX, World, edit, save, wld, worldgen};
use tr_render::{Atlas, Gpu, SpriteRenderer};
use winit::keyboard::KeyCode;
use winit::window::Window;

use crate::achievements;
use crate::app::flow::{FrontScreen, KeyboardSession, KeyboardTail, tr_ui_preset};
use crate::assets;
use crate::audio;
use crate::banners;
use crate::biome::{advance_bg_alphas, advance_bg_style_with_instant_menu};
use crate::chat;
use crate::craft;
use crate::emotes;
use crate::inv;
use crate::item::{EMPTY_SLOT, HOTBAR, INV, ItemDrop, ItemSlot};
use crate::map;
use crate::menu;
use crate::net;
use crate::npc::{Npc, NpcKind};
use crate::persist;
use crate::player::{self, Player};
use crate::projectile::ProjectilePool;
use crate::rain::Rain;
use crate::registry;
use crate::render::debug::{DebugCache, StatsAcc};
use crate::render::entities::{NpcAssets, PlayerAssets, make_npc_assets, make_player_assets};
use crate::render::sky::{SkyAssets, make_sky_assets};
use crate::render::tiles::{DrawScratch, TileDrawStats};
use crate::settings;
use crate::ui;
use crate::ui::text::font_width;
use crate::world_sim;
use crate::world_sim::step::FixedStepper;

// ---
/// Multiplayer role of this process (`M6`).
pub(crate) enum NetRole {
    Off,
    Host(net::Server),
    Client(net::Client),
}

pub(crate) struct App {
    pub(crate) window: Option<Arc<Window>>,
    pub(crate) gpu: Option<Gpu>,
    pub(crate) renderer: Option<SpriteRenderer>,
    /// M1.4-BG-18 phase 2 harness (`TR_POST=1`): the post-pass pipeline routing
    /// the scene through an offscreen target + filter pass. Phase 3's
    /// `ApplyVisuals` driver decides per-frame whether a filter runs.
    pub(crate) post: Option<tr_render::PostPipeline>,
    /// Noise image (`Images/Misc/noise`) uploaded for the post pass bindings.
    pub(crate) noise_tex: Option<wgpu::Texture>,
    /// `Images/NoirNoise` — the `Noir` row's image (`ScreenEffectInitializer.cs:29`).
    pub(crate) noir_noise_tex: Option<wgpu::Texture>,
    /// `Images/DSTNoise` — the `Sepia` row's image (`ScreenEffectInitializer.cs:28`,
    /// A07-0269).
    pub(crate) dst_noise_tex: Option<wgpu::Texture>,
    /// M1.4-BG-18 phase 4: the water coverage mask target (created with `post`;
    /// its texture only exists while WaterDistortion is wanted and water is in
    /// view).
    pub(crate) water_mask: Option<tr_render::WaterMask>,
    /// S1-G-13: the render-target family (`Main.InitTargets`,
    /// `Main.cs:58160-58216`) — seven world-space `WorldSceneLayerTarget`
    /// caches + skyTarget/screenTarget/screenTargetSwap. Allocated by the
    /// `EnsureRenderTargetContent` call at the draw head
    /// (`Main.cs:61644`/`:58152-58158`); no draw pass consumes the layers
    /// yet (the port's single cached world range is unchanged — ANALYSIS
    /// "The render-target family (S1-G-13)"). The capture mode's
    /// `DrawCapture` chunk render is the consumer this seam waits for.
    pub(crate) targets: Option<tr_render::RenderTargetFamily>,
    /// S1-G-13 consumers: the one `TargetCompositor` the six composite sites
    /// share (`Main.DoDraw`'s `spriteBatch.Draw(target.Texture, ...)` — the
    /// port rebuilds the bind group per draw, the instance buffer persists).
    /// Allocated lazily beside the family.
    pub(crate) target_compositor: Option<tr_render::TargetCompositor>,
    /// `CaptureCamera._frameBuffer` (`CaptureCamera.cs:97`) + the per-capture
    /// `_scaledFrameBuffer` (`:155`): held across the chunks of a capture. The
    /// 2048² `_frameBuffer` lives for the CaptureCamera lifetime and is only
    /// disposed in `CaptureCamera.Dispose` (`:415-418`); `finish_capture` clears
    /// only the per-capture scaled buffer (`:395-399`).
    pub(crate) capture_frame_buffer: Option<(wgpu::Texture, wgpu::TextureView)>,
    pub(crate) capture_scaled_buffer: Option<(wgpu::Texture, wgpu::TextureView, u32)>,
    /// The 2048² capture layer family (seven world layers + sky/screen):
    /// allocated once per capture beside the framebuffers and reused by every
    /// 128-tile chunk (`CaptureCamera.cs:97-100`), cleared at capture finish.
    pub(crate) capture_family: Option<tr_render::RenderTargetFamily>,
    /// S1-G-13 consumers: `Main.renderCount`'s port for the gated layer path
    /// — the lighting phase index `LightingEngine.ProcessArea` publishes
    /// (`LightingEngine.cs:90-103`: MinimapUpdate→3, ExportMetrics→0, Scan→1,
    /// Blur→2, cycling every frame). Vanilla starts at 99 (`Main.cs:958`) —
    /// "refresh no layer group" — and re-pins 99 around the capture/renderNow
    /// lighting bursts (`:58333`/`:58683`, `:63548`/`:63551`); the port
    /// matches (99 here), and the `_ => 1` arm of `render_layer_targets`
    /// resumes the 1→2→3→0 cycle.
    pub(crate) layer_render_count: i32,
    /// S1-G-13 consumers: the last draw region's `LightParams` snapshot —
    /// the capture chunk render (`Main.DrawCapture`, `Main.cs:56727-56732`)
    /// re-lights its area with the frame's ambient parameters. `None` until
    /// the first draw; the capture tick falls back to the default params.
    pub(crate) capture_light_params: Option<tr_core::lighting::LightParams>,
    /// `Main.SceneState` — the phase-1 tr-core port; `update_scene` steps its
    /// fades and the filter driver reads its intensities.
    pub(crate) scene_state: tr_core::scene::SceneState,
    /// `Sandstorm` — the event state machine; the storm machine ticks in
    /// `update_scene` and the storm filters read its severity.
    pub(crate) sandstorm: tr_core::scene::Sandstorm,
    /// W4-c40: `SkyManager.Instance["Sandstorm"]` (`SandstormSky.cs`) — the
    /// sky tint quad's fade state; the `SceneState.cs:97` edge flips it in
    /// `update_scene`, `SkyManager.Update` fades it in `ambience_phase`,
    /// the sky pass draws it at the `DrawRemainingDepth` flush.
    pub(crate) sandstorm_sky: crate::render::sandstorm_sky::SandstormSky,
    /// M1.4-BG-18 phase 3: the `ApplyVisuals` driver (`app::filters`) — filter
    /// board, storm shader state and the winner uniform the post branch
    /// applies.
    pub(crate) filter_driver: crate::app::filters::FilterDriver,
    pub(crate) world: World,
    pub(crate) atlas: Option<Atlas>,
    /// The world-independent half of the atlas content, kept decoded so a world
    /// swap (`swap_world`) repacks it instead of re-reading ~7 000 sheets from
    /// disk. `None` until the first build; the content dir is fixed for the
    /// process, so the pixels cannot go stale.
    pub(crate) static_sheets: Option<Vec<tr_render::atlas::AtlasImage>>,
    /// The decoded retail font glyph tables — the other world-independent cost
    /// of a load (~1–2 s). Cached beside [`App::static_sheets`] for the same
    /// reason; the `FontAtlas` page texture rides [`App::font_atlas`] instead of
    /// being rebuilt.
    pub(crate) fonts_cache: Option<assets::FontTables>,
    /// The packed BC2 font pages the renderer uploads (`loop`'s
    /// `SpriteRenderer::new`); `None` without the retail fonts.
    pub(crate) font_atlas: Option<tr_render::FontAtlas>,
    pub(crate) lookups: assets::Lookups,
    /// l8-assets L8-3 — tile/wall types already tried by the lazy repack.
    /// Without this a sheet whose file is absent would rebuild the world
    /// half every frame (the draw re-records the miss). One try per id until
    /// the next successful repack, which keeps here only kinds still used in
    /// the world with no sheet (so a re-placed type can repack again).
    pub(crate) requested_tile_sheets: std::collections::BTreeSet<u16>,
    pub(crate) requested_wall_sheets: std::collections::BTreeSet<u16>,
    /// The live cloud field (W4-g69): `Main.cloud[200]` + the `numClouds`
    /// statics (`crate::cloud::CloudField`), ticked by the world tick and
    /// drawn by `render/sky.rs`'s three `DrawClouds_*` passes.
    pub(crate) cloud_field: crate::cloud::CloudField,
    pub(crate) sky: SkyAssets,
    /// `Main.bgStyle`: the biome background style currently being drawn (0 forest,
    /// 2 desert, 4 ocean, 7 snow; the full vanilla table also has 1/3/5/6/8/9/10..14).
    pub(crate) bg_style: i32,
    /// `Main.bgDelay`: ticks to wait before starting a new transition (30
    /// normally, 60 whenever the TARGET style is forest, `IsForest[newBackgroundStyle]`);
    /// on the switch `bgDelay = 0` if the target is forest, else `-60` while the
    /// cooldown counts back up (`DrawBG_HandleBackgroundTransition`,
    /// `Main.cs:65789-65814`).
    pub(crate) bg_delay: i32,
    /// `Main.instantBGTransitionCounter`: forces `bgStyle` on the first frames
    /// after a world load so the background starts on the right biome.
    pub(crate) bg_instant: i32,
    /// `Main.BlackFadeIn` (`Main.cs:562`): the teleport black fade overlay.
    /// Armed 255 by `BlackFadeCameraTeleport` (`:64263`); the world draw paints
    /// `Color(0, 0, 0, min(BlackFadeIn, 255))` and decrements it by 25 per
    /// drawn frame (`:64124-64137`).
    pub(crate) black_fade_in: i32,
    /// `Main.renderNow` (`Main.cs:598`): one-shot forced full rebuild/relight.
    /// Armed by `Player.Teleport` (`:37819`) and `BlackFadeCameraTeleport`
    /// (`:64260`); the next world draw (`:63546-63558`) drops the frame cache
    /// (`world_key = None`) and clears it.
    pub(crate) render_now: bool,
    /// `Main.bgAlphaFrontLayer` (16 slots): per-front-layer cross-fade alpha.
    pub(crate) bg_alpha_front: [f32; 16],
    /// `Main.bgAlphaFarBackLayer` (16 slots): per far-back (mountain) layer alpha.
    pub(crate) bg_alpha_far: [f32; 16],
    /// `Main.treeMntBGSet1..4` as the animation leaves them: the live hill
    /// ids of the four forest sets (`setBG` seeds them,
    /// `DoUpdate_AnimateBackgrounds` steps the animated families in place).
    pub(crate) forest_hills: [[i32; 2]; 4],
    /// `Main.bgFrame`/`bgFrameCounter` for the four forest slots
    /// (`DoUpdate_AnimateBackgrounds_UpdateForest`, `Main.cs:19938-20015`).
    pub(crate) forest_bg_anim: world_sim::bg_animation::ForestBgAnimation,
    /// `WorldGen.BackgroundsCache` (`BackgroundChangeFlashInfo.cs`): the
    /// style-change flash the `DrawChangeOverlay` passes read.
    pub(crate) bg_flash: world_sim::bg_animation::BackgroundChangeFlash,
    /// The live star field (`Star.cs`, W4-g70 lane 8): spawn/update/
    /// NightSetup/StarFall — the draw reads `stars.stars`.
    pub(crate) stars: crate::star_field::StarField,
    pub(crate) player_assets: PlayerAssets,
    pub(crate) player: Option<Player>,
    pub(crate) follow_player: bool,
    pub(crate) player_step: FixedStepper,
    pub(crate) npc_step: FixedStepper,
    pub(crate) npcs: Vec<Npc>,
    /// `Player.talkNPC` (`Player.cs:4005`, latched by `SetTalkNPC` `:4363-4392`) —
    /// the NPC the chat dialog is open for (`App::npcs` index, re-resolved by
    /// `remap_npc_latches` after the Vec compacts); `None` is the C#'s `-1`.
    pub(crate) talk_npc: Option<usize>,
    /// `Main.npcChatText` (`Main.cs:1755`) — the chat dialog's line.
    pub(crate) npc_chat_text: String,
    /// `NPCChatPanel.PrepareText`'s LOCAL `chatTextToShow`
    /// (`NPCChatPanel.cs:191-201`): the Dryad Joja-Cola reminder is a
    /// display-only override — `OverrideChatTextWithShenanigans` mutates the
    /// local, and only the reroll arm writes `Main.npcChatText` back
    /// (`:206`). `None` = show the canonical text (a13-world-01-2).
    pub(crate) chat_text_override: Option<String>,
    /// `BigProgressBarSystem._currentBar`'s latched target
    /// (`BigProgressBarSystem.cs:82-92`): the `BossBarLatch` (`_currentBar`
    /// class + aimed NPC's stable uid, c2383) the boss bar follows. The C#
    /// re-runs `TryFindingNPCToTrack` only while the bar is null, so the
    /// selection is sticky; the port re-validates this latch each draw via
    /// `ui::bars::bar_for_latch` (which runs the class's
    /// `TryFindingAnother*Piece` when the aimed uid vanished, A08-0089) and
    /// re-scans only when it stops validating (a13-draw-05-2); local-player
    /// hits overwrite it through `TryTracking` (A08-0088). A `Cell` because
    /// the draw pass holds shared borrows of `App` while it latches.
    pub(crate) tracked_boss: std::cell::Cell<Option<crate::ui::bars::BossBarLatch>>,
    /// `Main.destroyerHB` (`Main.cs:366`): the Destroyer chain's shared
    /// 49:50-smoothed bar anchor, written by the health-bar pass
    /// (`Main.cs:47179-47199`). A `Cell` because the draw holds shared
    /// borrows of `App` while it smooths.
    pub(crate) destroyer_hb: std::cell::Cell<Vec2>,
    /// `NPCChatPanel._lastHovered` (`NPCChatPanel.cs:32`) — the hovered
    /// interaction index; the hover-change edge plays sound 12 (`:157-160`)
    /// and `Close` resets it to −1 (`:267`).
    pub(crate) npc_chat_last_hovered: i32,
    /// `UIVirtualKeyboard._cancelCacheSign` (`UIVirtualKeyboard.cs:28`,
    /// static ctor `:1084`): the sign editor's cancelled text —
    /// `CacheCanceledInput(1)` parks it (`:1031-1037`), the restore key
    /// spends it (`RestoreCanceledInput`, `:1039-1047`). W4-f22.
    pub(crate) sign_cancel_cache: String,
    /// A10-0068 — the inline sign editor state (`Main.InputTextSign`,
    /// `Main.cs:20062-20079`), live only on short screens where
    /// `CanShowVirtualKeyboard(1)` is false (`Main.screenHeight <= 700`,
    /// `UIVirtualKeyboard.cs:1126-1133`): `Some` means `Main.editSign` is
    /// true with no `UIVirtualKeyboard` state (the `FrontScreen::Keyboard`
    /// `SignEdit` session is replaced by the dialog's own `npcChatText`).
    pub(crate) sign_inline: Option<crate::signs::InlineSignEdit>,
    /// `Main.signHover` (`Main.cs:2231`, declared init -1): the hovered
    /// sign's record index — the bubble-latch scan sets it
    /// (`Player.cs:32108-32111`), `MouseOversClear` (`Main.cs:47750`)
    /// clears it per update, `DrawMouseOver` (`:42940-42986`) prints the
    /// text preview. W4-f22.
    pub(crate) sign_hover: i32,
    /// `Main.signBubble` (`Main.cs:2079`): the placed-sign bubble latch —
    /// `Player.cs:32105` sets it whenever a sign tile is hovered in reach,
    /// `MouseOversClear` (`Main.cs:47751`) clears it. W4-f22.
    pub(crate) sign_bubble: bool,
    /// `Main.signX/signY` (`Main.cs:2081`/`:2083`): the bubble anchor in
    /// world pixels — `(origin.x*16 + 16, origin.y*16)` (`Player.cs:
    /// 32106-32107`). W4-f22.
    pub(crate) sign_x: i32,
    pub(crate) sign_y: i32,
    /// `Main.npcChatPortraitFrameCounter` (`Main.cs:1771`) — the portrait
    /// hop clock: `DrawNPCPortrait` reads THEN increments it per drawn
    /// frame (`:40335`), `DoNPCPortraitHop` (`:40675-40678`) resets it to 0.
    /// The Detailed-arm DRAW consumes it (`ui::chat_portrait`, W4-g58
    /// retire); CloseUp/FullBodyRetro stay deferred (portrait-system lane)
    /// (research/240's portrait census).
    pub(crate) npc_chat_portrait_frame_counter: i32,
    /// `Player.currentShoppingSettings` (`Player.cs:2916`) — latched by
    /// `SetTalkNPC` (`Player.cs:4383-4390`): the talk open runs
    /// `ShopHelper.GetShoppingSettings`, the close resets to `NotInShop`
    /// (`{1f, ""}`). The happiness button + the shop chrome read it.
    pub(crate) shopping_settings: crate::happiness::ShoppingSettings,
    /// W4-f30 — `NPC.PreventJojaColaDialog` (`NPC.cs:6660`): the Dryad's
    /// Stardew bit latches it after the gift so the cola reminder does not
    /// re-print over the thank-you line. Cleared on the chat close
    /// (`NPC.cs:95058`).
    pub(crate) prevent_joja_cola_dialog: bool,
    /// W4-f30 — `NPC.RerollDryadText` (`NPC.cs:6662`): the Stardew bit's
    /// text-reroll state machine (`NPCChatPanel.cs:199-208`): 2 right after
    /// the gift, 1 once the Dryad enters the animation state 24, 0 once she
    /// leaves it (the chat re-rolls to `GetChat()`).
    pub(crate) reroll_dryad_text: i32,
    /// `Main.combatText[100]` (`CombatText.cs:65`): the floating damage
    /// numbers, indexed and updated like the C# pool.
    pub(crate) combat_texts: Vec<crate::combat_text::CombatText>,
    /// `PopupText.popupText[20]` (`PopupText.cs:11-12`): the item-name
    /// popups — the reforge reveal (`Main.cs:41906`) is the only spawn
    /// site the port has (W4-g57).
    pub(crate) popup_texts: crate::popup_text::Pool,
    pub(crate) npc_assets: NpcAssets,
    pub(crate) npc_timer: f32,
    /// The worm chain id counter (`AI_006`'s chain identity) — the head
    /// takes the next id, the segments share it.
    pub(crate) next_worm_id: u32,
    /// The NPC id counter (`NPC.whoAmI`, `NPC.cs:6145`) — the stable
    /// identity the boss-part links ride (`ai[3]`, `localAI[0..2]`). The
    /// C#'s id is the NPC slot; the port's list compacts every frame, so
    /// the id is handed out once and never reused.
    pub(crate) next_npc_uid: u32,
    /// Audit 4 c25492 — `NPC.plantBoss` (`NPC.cs:6141`): the stable uid of
    /// the Plantera slot (0 = `plantBoss < 0`). Set while a Plantera is in
    /// the pool and cleared only when that slot is released (the dense
    /// pool's death-retain compaction, the `ResetNPCSlotData` `:8429-8432`
    /// analog) — never cleared by `hp <= 0` / `checkDead`.
    pub(crate) plant_boss_uid: u32,
    /// The Journey powers (`GameContent/Creative/CreativePowers.cs`).
    pub(crate) creative_powers: crate::creative::CreativePowers,
    /// `Main._gameModeDifficultyOverride` (`Main.cs:359`,
    /// `UpdateCreativeGameModeOverride` `:17294-17305`): the Journey
    /// difficulty slider's NPC strength multiplier, re-derived once per
    /// game update (`DoUpdate`, `:16847`). `None` outside a Journey world —
    /// `Main.Difficulty` / [`Self::world_difficulty`] then answers the world's
    /// own `game_mode` (1 => 2.0 Expert, 2 => 3.0 Master, else 1.0 Classic)
    /// plus the For the Worthy +1.0 (`Main.cs:2901-2926`).
    pub(crate) game_mode_difficulty_override: Option<f32>,
    /// `Main.LocalPlayerCreativeTracker.ItemSacrifices`
    /// (`ItemsSacrificedUnlocksTracker.cs`) — the research counts (W4-c24).
    /// The `.plr` `creativeTracker` block (`Player.cs:54911`/`:55696-55699`)
    /// carries them through `research::save_pairs`/`load_pairs` (the W4-f44
    /// serialization seam's `research: Vec<(String, i32)>` shape).
    pub(crate) research: crate::research::ResearchTracker,
    /// `PlayerFileData._playTime` (the loaded `.plr`'s `playTime` ticks) and
    /// the live session timer (`StartPlayTimer`, `IO/PlayerFileData.cs:
    /// 143-178`). The save writes `base + elapsed` in 100 ns ticks
    /// (`Player.cs:55477`, a15-plr07-3).
    pub(crate) play_time_base_ticks: i64,
    pub(crate) play_time_started: Option<std::time::Instant>,
    /// A09-0009/A09-0010 — the `.plr` path the live `self.player` (its
    /// difficulty, and the play-time base) was hydrated from: the port's
    /// `Main.ActivePlayerFileData` stand-in for the character loaded into
    /// `Main.player[Main.myPlayer]` (`SelectPlayer` → `SetAsActive`,
    /// `PlayerFileData.cs:62-66`). Set by `App::new` when its `.plr` read
    /// succeeded and by `apply_loaded_character`; `None` on a fresh
    /// `new PlayerFileData()` reset.
    pub(crate) loaded_player_path: Option<PathBuf>,
    /// `Main.CreativeMenu` (`CreativeUI.cs`) + `UICreativePowersMenu`'s state
    /// (W4-c24): the toggle, the open category, the sacrifice slot and the
    /// research animation.
    pub(crate) journey: ui::journey::JourneyMenu,
    /// The debug cheat-sheet panel (`debug_panel.rs` — the self-contained
    /// module; delete the field + the module + the call sites to remove).
    /// Compiled only with the `debug` feature (see `tr-app/Cargo.toml`).
    #[cfg(feature = "debug")]
    pub(crate) debug_panel: tr_debug::Panel,
    /// The favorited inventory slots (`Item.favorited`'s port — the slot
    /// indices, not the per-item flag; the v1 tracks the slot positions).
    pub(crate) favorite_slots: Vec<usize>,
    /// The Goblin Army spawn cadence (the 2-second invasion pass).
    pub(crate) invasion_spawn_timer: f32,
    /// The open shop — the NPC's Vec index (`Main.npcShop`; the stock and
    /// the mood captured at the open), re-resolved by `remap_npc_latches`
    /// after the Vec compacts.
    pub(crate) shop_npc: Option<usize>,
    /// `Main.npcShop`'s shop index (`Main.SetNPCShopIndex`, `Main.cs:41549-41552`;
    /// `0` = closed) — compared beside [`Self::shop_npc`] so a switch between
    /// two shops of one NPC (Painter 15 -> Decor 25) clears the sellback memo
    /// (`Main.UpdateOldNPCShop`, `Main.cs:18484-18491`, A03-0060).
    pub(crate) shop_index: u32,
    /// The stock captured at the open (`Chest.item[]`) — the rows carry
    /// their per-row price fields (`Item.shopCustomPrice`/`buyOnce`/
    /// `isAShopItem`), priced by `Item.GetStoreValue`. Sold-in rows append
    /// as buyOnce clones (`Chest.AddItemToShop`); a buyOnce row depletes
    /// and turns to air (`ItemSlot.cs:2090-2093`).
    pub(crate) shop_stock: Vec<crate::shop::ShopEntry>,
    /// `Main.shopSellbackHelper` (`Main.cs:1775`): the bought-goods memo
    /// the sell payout refunds through (`Player.cs:35191-35195`); cleared
    /// whenever the shop index changes (`Main.UpdateOldNPCShop`,
    /// `Main.cs:18204-18211`).
    pub(crate) shop_sellback: crate::shop::SellbackHelper,
    /// The happiness multiplier captured at the shop open — the W4-f37
    /// capture seam (`world_sim/npcs.rs`'s `try_open_town_shop_at_cursor`,
    /// gated `talk_npc != Some(idx)`). The TRANSACTION readers (buy/sell/
    /// reforge/nurse/tax/chrome) all read the `shopping_settings` latch
    /// instead (`Player.cs:35382-35388` etc. — `currentShoppingSettings`'
    /// only write site is `SetTalkNPC` `:4389`); this field stays as the
    /// f37 merge side's shop-open capture (research/240, the buy-lane
    /// repoint census).
    pub(crate) shop_mood: f32,
    /// `Player.discountAvailable` (`Player.cs:25638`): refreshed from
    /// `discountEquipped` when no shop is open; the Discount Card writer
    /// lands with the equipment pass (S1-C-12) — the price arms
    /// (`Player.cs:35369-35378`) consume it today.
    pub(crate) discount_available: bool,
    /// The closed shop — the state cleared (`Main.npcShop = -1`'s
    /// equivalent).
    pub(crate) shop_closed_flag: bool,
    /// `Main.InReforgeMenu` (`Main.cs:40022-40029`): the Tinkerer's chat
    /// option flips it beside the shop; `close_shop` clears it.
    pub(crate) in_reforge_menu: bool,
    /// `Main.reforgeItem` — the slot at the menu's (50, 270); the transfer
    /// keeps it at one item (`ItemSlot.cs:821-836`).
    pub(crate) reforge_slot: ItemSlot,
    /// `Main.reforgeItem.favorited` (ctx 5): the port's positional
    /// `favorite_slots` has no entry for the reforge slot, so this carries its
    /// favourite bit; ctx 5 is in `retainFavoriteOnMoveAt`
    /// (`ItemSlot.cs:366`, `:1227-1235`), so it travels with the item on every
    /// swap and `GetAlternateClickAction`'s head guard (`:604-607`) refuses
    /// the shift cursor while set.
    pub(crate) reforge_favorite: bool,
    /// `Main.reforgeCooldown` (`Main.cs:1945`): 60 ticks after a top-tier
    /// roll (`:43008`), decremented per tick (`:17396-17398`) and cleared
    /// while the button is unhovered (`:42661`).
    pub(crate) reforge_cooldown: i32,
    /// `Main.mouseReforge` (`Main.cs:2127`): the reforge button's hover latch,
    /// set in the draw block (`:42746-42750`) and read by the per-frame
    /// scale/cooldown update (`:42652-42665`).
    pub(crate) mouse_reforge: bool,
    /// `Main.reforgeScale` (`Main.cs:2129`, declared init 0.8): the button's
    /// hover animation scale — +0.02/frame toward 1 while hovered, −0.02
    /// toward 1 while not (`:42652-42665`).
    pub(crate) reforge_scale: f32,
    /// `Main.hairWindow` (`Main.cs:706`): the Stylist's hair-restyle window
    /// is open (`OpenHairWindow`, `:44800-44811`). W4-f37: the state machine
    /// lands here; the panel DRAW is the recorded M4-TOWN-17 deviation.
    pub(crate) hair_window: bool,
    /// `Main.oldHairStyle` (`Main.cs:2559`): the hair index latched at the
    /// window open (`:44807`) — Cancel restores it (`:44817`), the price reads
    /// the change (`:44935`).
    pub(crate) old_hair_style: i32,
    /// `Main.oldHairColor` (`Main.cs:2561`): the hair tint latched at the
    /// open (`:44808`) — Cancel restores it (`:44818`), the price reads the
    /// change (`:44939`).
    pub(crate) old_hair_color: [u8; 3],
    /// `Main.hairStart` (`Main.cs:2557`): the style grid's first visible index,
    /// scrolled ±5 per wheel notch / ±15 per arrow click, clamped to
    /// `0..=count-15` (`:44882-44932`).
    pub(crate) hair_start: i32,
    /// `Main.hBar`/`sBar`/`lBar` (`Main.cs:2631-2635` statics: hBar/sBar −1,
    /// lBar 1; all reset −1 at `OpenHairWindow`, `:44802-44804`): the HSL
    /// slider positions, −1 = "seed from the current colour on the first draw"
    /// (`:45150-45154`).
    pub(crate) hair_h_bar: f32,
    pub(crate) hair_s_bar: f32,
    pub(crate) hair_l_bar: f32,
    /// `Main.npcChatFocus1`/`npcChatFocus2` (`Main.cs:1858`/`:1860`): the
    /// Buy/Cancel labels' hover latches — the hover-edge sound 12 fires on
    /// the transition (`:45017-45030`/`:45074-45087`).
    pub(crate) hair_buy_hover: bool,
    pub(crate) hair_cancel_hover: bool,
    /// `Main.grabColorSlider` (`Main.cs:2639`): 0 none, 1 hue, 2 saturation,
    /// 3 lightness — the dragged slider keeps its grab while the mouse holds.
    pub(crate) hair_grab_slider: i32,
    /// `NPC.noSpawnCycle` (`NPC.cs:6193`): one spawn call is suppressed while
    /// set, then the flag clears (`NPC.SpawnNPC`, `NPC.cs:81146-81150`); the
    /// writes are the CheckActive/checkDead deactivations (`:78949`/`:79093`)
    /// and the shimmer statue-poof / item-drop arms (`:92813`/`:92830`).
    pub(crate) spawn_no_cycle: bool,
    pub(crate) attack_cd: f32,
    pub(crate) inventory: [ItemSlot; INV],
    /// The non-grid inventory slots (`EquipSlots`): coins, ammo, equipment,
    /// vanity, dye, misc equips and the trash slot (`Main.DrawInventory`).
    pub(crate) equip: inv::EquipSlots,
    /// `Main.EquipPage`: 0 armour/vanity/dye, 2 misc equips, 3 camera.
    pub(crate) equip_page: i32,
    /// `Main.EquipPageSelected` (`Main.cs:749`): the page the player *asked*
    /// for with the tab icons (`DrawPageIcons`' click arm, `:43982-43988`).
    /// `Main.EquipPage` above is the page actually drawn, recomputed every frame
    /// by `ItemSlot.SelectEquipPage` (`ItemSlot.cs:4657-4687`) from the held item
    /// and falling back to this when nothing overrides it (`Main.cs:43996-44000`).
    pub(crate) equip_page_selected: i32,
    /// `ItemSlot.dyeSwapCounter` (`ItemSlot.cs:3549-3564`): the round-robin
    /// slot `DyeSwap` starts its empty scan from and advances past.
    pub(crate) dye_swap_counter: usize,
    /// The LIVE equip set's loadout-share flags — `Item.favorited` over
    /// `Player.armor[0..20]` then `Player.dye[0..10]` (bit `i` = armor slot
    /// `i`, bit `20 + j` = dye slot `j`). In the equip contexts the flag is
    /// the share toggle (`ItemSlot.canLoadoutShareAt`, `ItemSlot.cs:395-399`),
    /// not the grid favourite (`App.favorite_slots` owns those). Swaps with
    /// the stored sets on a loadout change (`EquipmentLoadout.Swap`).
    pub(crate) equip_share_flags: u32,
    /// `ItemSlot._lastTimeForVisualEffectsThatLoadoutWasChanged`
    /// (`ItemSlot.cs:312`, `RecordLoadoutChange` `:2794-2797`): the
    /// `Main.timeForVisualEffects` stamp of the last loadout swap — the
    /// equipment-slot white flash decays over 30 frames from it
    /// (`GetColorByLoadout`, `:2786`). The C# static starts at 0, so a fresh
    /// session flashes toward white for the first 30 ticks (B5).
    pub(crate) loadout_change_time: f32,
    /// `Main.loadoutMouseOver` (`Main.cs:41990`'s `DoStatefulTickSound` ref):
    /// the hovered loadout button index, -1 = none — the 12 cue fires on a
    /// change onto a button (`Main.cs:3249-3259`).
    pub(crate) loadout_mouse_over: i32,
    // A09-0317: the `clientCloneLoadouts` snapshot lives in `net_clone_items`
    // (the live `5`-diff baseline, re-seeded by `reclone_loadout_items`).
    pub(crate) selected: usize,
    /// `Player.selectedItemState` (`Player.cs:414-568`) — the buffered /
    /// overridden halves of the selection machine (S1-P-i54); the live
    /// slot stays `selected` above. The switch applies only when idle
    /// (`CanChangeSelectedItemImmediately`, `:428-438`).
    pub(crate) selection: crate::hotbar::SelectionState,
    /// `Main.blockMouse` (`Main.cs:2445`): a mid-use switch blocks the
    /// held left button until its release (`OnSelectionChanged`,
    /// `Player.cs:563`; the release clears it, `TriggersSet.cs:846`).
    pub(crate) block_mouse: bool,

    pub(crate) hotbar_scales: [f32; HOTBAR],
    /// Escape toggles the inventory panel (`Main.OpenInventory`), it no longer quits.
    pub(crate) inventory_open: bool,
    /// `Main.BestiaryTracker` (`BestiaryUnlocksTracker.cs`): the per-world
    /// bestiary state — the kill counts plus the sighted/chatted credit-id
    /// sets. For a `.wld` it rides world-file section 10 (`SaveBestiary:3396`);
    /// for the native `.trwld` the kills ride the sidecar's v5 line, which the
    /// sights/chats have no equivalent for (they stay empty).
    pub(crate) bestiary: tr_core::bestiary::WorldBestiary,
    /// `AchievementsHelper._lastResearchVersion` (`AchievementsHelper.cs:17`):
    /// the static latch `CheckResearchAchievement` compares the tracker's
    /// `LastEditId` against to skip unchanged frames.
    pub(crate) last_research_version: i32,
    /// `WorldGen.TownManager` (`TownRoomManager.cs`): one room per town NPC,
    /// loaded from world-file section 9 (`SaveTownManager`'s list) and rebuilt
    /// by the load fix-ups.
    pub(crate) town_rooms: crate::town::TownRooms,
    /// `NPC.ShimmeredTownNPCs` (`NPC.cs:6071`): the `bool[NPCID.Count]`
    /// bitmap the NPC section's first list persists (truth indices).
    pub(crate) shimmered_npcs: crate::town::ShimmeredTownNpcs,
    /// `IngameFancyUI.OpenUIState(Main.BestiaryUI)`'s port — the bestiary
    /// screen over the world, opened from the inventory's bestiary button
    /// (`Main.cs:42420-42470`): the bool screen-open flag (`true` while the
    /// bestiary overlay is shown; the selected entry's info page rides
    /// [`Self::bestiary_selected`]).
    pub(crate) bestiary_open: bool,
    /// BUG-11: `Main.ingameOptionsWindow` (`Main.cs:2025`) — the in-game
    /// options window the inventory's Settings button opens
    /// (`IngameOptions.Open`, `IngameOptions.cs:56`).
    pub(crate) ingame_options: crate::ui::ingame_options::IngameOptions,
    /// The bestiary overlay's selected entry (`Some(index)` = an entry's info
    /// page is open, `None` = the list page).
    pub(crate) bestiary_selected: Option<usize>,
    /// The `UIBestiaryTest` working-set state (W4-e23): the filter/sort
    /// engine, the page offset, the option-grid latch and the search bar
    /// (`ui::bestiary_screen::BestiaryUi`). Rebuilt on open
    /// (`OnOpenPage:63-66`) and on every contents change.
    pub(crate) bestiary_ui: crate::ui::bestiary_screen::BestiaryUi,
    /// `Main.bestiaryMouseOver` (`Main.cs:1301`) — the inventory bestiary
    /// button's hover latch for `Main.DoStatefulTickSound` (`:42463`, K6-22).
    pub(crate) bestiary_button_mouse_over: bool,
    /// `Main.chatMonitor` + `Main.drawingPlayerChat`/`Main.chatText` — the
    /// chat state (M6-CHAT-1).
    pub(crate) chat: chat::ChatMonitor,
    /// `Main.chatRelease` (`Main.cs:18546`'s `DoUpdate_Enter_ToggleChat`
    /// suppression) — the frame the chat was opened by an Enter; a
    /// same-frame Alt+Enter chord (`:18667`) closes it again instead of
    /// leaving a chat the C# never opens (a13-loop-04-4).
    pub(crate) chat_opened_frame: u64,
    /// `EmoteBubble.byID` + the wheel state (M6-EMOTE-1).
    pub(crate) emotes: emotes::EmoteSystem,
    /// `UIScrollbar._isDragging`'s `_dragYOffset` for the emote wheel's bar
    /// (`UIScrollbar.cs:23-27`, `LeftMouseDown` `:131-135`) — W4-g54.
    pub(crate) emote_scroll_drag: Option<f32>,
    /// A08-0033 — `UserInterface` `LastDown` of the open emote wheel's left
    /// button: the card or Back panel latched on the press; its `OnLeftClick`
    /// runs on the release while the pointer is still inside the element.
    pub(crate) emotes_click_left: Option<ui::emotes::WheelClick>,
    /// `BannerSystem`'s kill tally + claimable counts (M2-BUFF-8, W4-e24).
    pub(crate) banners: banners::BannerSystem,
    /// `FakeCursorItem` (`GameContent/FakeCursorItem.cs`): the pending-claim
    /// cursor overlay the BannerClaimingUI shows while a banner claim is in
    /// flight (W4-e24). The single-player loopback adds then removes it
    /// within one claim, so it reads empty between claims.
    pub(crate) fake_cursor: banners::FakeCursorItem,
    /// The mirrored state of the `82` NetModule systems whose gameplay stores
    /// are otherwise unported (module 13 leashed entities, module 14
    /// unbreakable-wall scan). R-L7-5.
    pub(crate) net_stores: netmodules::NetStores,
    /// The homeless town NPCs' look-for-home timer (`lookForHomeTimeout`'s
    /// stand-in; M4-TOWN-1).
    pub(crate) town_look_timer: f32,
    /// `Main.checkForSpawns` + `Main.townNPCCanSpawn` +
    /// `WorldGen.prioritizedTownNPCType` (`Main.cs:65542-66116`) — the town
    /// NPC arrival gates (M4-TOWN-1b).
    pub(crate) town_arrival: crate::town_arrival::ArrivalState,
    /// `WorldGen.homelessSpawnTimeout`/`LastFoundHouse`/`npcSpawnDelay`/
    /// `npcSpawnPeriod`/`canSpawn`/`currentlyTryingToUseAlternateHousingSpot`
    /// (`WorldGen.cs:4244`/`:4320`/`:4238`/`:4240`/`:4282`/`:4322`) — the
    /// homeless-arrival + SpawnTownNPC statics (W4-d119 phase 2).
    pub(crate) town_spawn: crate::town_spawn::TownSpawnStatics,
    /// The growth walkers' `TrySpawningTownNPC` spawn-request queue (W4-d119
    /// escalation 1): the pure tr-core walkers push `(x, y)` intents
    /// (`WorldGen.cs:72497`/`:73807`'s inline `SpawnTownNPC` calls) and
    /// `world_sim/growth.rs` drains them at the `UpdateWorldGen` slot.
    pub(crate) town_spawn_requests: Vec<(i32, i32)>,
    /// `Player.reuseDelay` (`Player.cs:1444`): the post-swing reuse lock in
    /// seconds (`Item.reuseDelay` ticks, `Item.cs:317`); M3-ITEM-5.
    pub(crate) reuse_delay: f32,
    /// `Player.pendingItemReuse` (`Player.cs:1460`): the fourth member of
    /// `UsingOrReusingItem` (`:4068-4078`). Set when a non-autoReuse swing's
    /// animation decrements to 0 with the use button held and the release
    /// latch forced (`:42819-42822`), cleared at the top of the next
    /// `ItemCheck` (`:42597`) or when the held slot airs out (`:42824-42828`).
    /// The loadout-swap gate (`:5663`) reads it through `UsingOrReusingItem`.
    pub(crate) pending_item_reuse: bool,
    /// W4-d15 — `Player.altFunctionUse` (`Player.cs:1822`): the right-click
    /// feature latch. `ItemCheck_ManageRightClickFeatures` (`:31646-31650`)
    /// arms 1 on the right-button press for the repeated-right-click items
    /// (`ItemID.Sets.ItemsThatAllowRepeatedRightClick`, `ItemID.cs:342` —
    /// the port's member is the Monk Staff T3 3858); the use-start gate
    /// converts 1 → 2 (`:42735-42738`), the animation-zero head clears 2
    /// (`:42673-42676`) and a released left button clears 1 (`:31691-31694`).
    /// The 3858's `ItemCheck_Shoot` arm (`:48736-48747`) reads 2 to fire the
    /// 708 alt swing (the aiStyle-142 709 volley) instead of the 707.
    pub(crate) alt_function_use: i32,
    /// `Main.Achievements` — the achievement registry (M6-ACH-1, the full
    /// 137-row initializer table with M6-ACH-2).
    pub(crate) achievements: achievements::AchievementManager,
    /// A08-0016 — `Main.achievementAdvisorMouseOver` (`Main.cs:1408`): the
    /// `AchievementAdvisor.DrawOneAchievement` hover latch for
    /// `DoStatefulTickSound` (`UI/AchievementAdvisor.cs:75`).
    pub(crate) achievement_advisor_mouse_over: bool,
    /// `UIAchievementsMenu`'s port (M6-ACH-2): the overlay state over the
    /// menu/world backdrop, opened from `Lang.menu[131]` (`Main.cs:48931`)
    /// or `TR_ACHIEVEMENTS=1`.
    pub(crate) achievements_open: bool,
    /// The list's scroll, in px (`UIScrollbar._viewPosition` via
    /// `UIList.DrawSelf`'s `_innerList.Top`, `UIList.cs:181`).
    pub(crate) achievements_scroll: f32,
    /// `UIList._items`' retained order (`UIList.UpdateOrder`,
    /// `UIList.cs:147-158`): the completed-first/id `CompareTo` snapshot
    /// (`UIAchievementListItem.cs:262-277`). The C# sorts only on
    /// `Add`/`Remove`/`OnActivate`/`FilterList` (`UIAchievementsMenu.cs:
    /// 163-175,190`) and never in `Draw`/`RecalculateChildren`, so a
    /// completion while the menu is open does NOT reorder rows until the
    /// next rebuild (c0642). Refreshed on open and on a category toggle;
    /// read through `ui::achievements::visible_rows_from_order`.
    pub(crate) achievements_order: Vec<usize>,
    /// `UIDebugCommandsList`'s overlay state (W4-d85 row 7) — opened by the
    /// `/hh` debug command (`ToolkitDebugCommands.cs:42-47` →
    /// `IngameFancyUI.OpenUIState`), gated on `DebugOptions.enableDebugCommands`
    /// (the port's `TR_DEBUG_COMMANDS` pin).
    pub(crate) debug_commands_open: bool,
    /// The wrapped search bar's contents (`_searchString`).
    pub(crate) debug_commands_search: String,
    /// The commands list's `UIScrollbar.ViewPosition`.
    pub(crate) debug_commands_scroll: f32,
    /// The commands list's scrollbar drag latch (`UIScrollbar._isDragging` /
    /// `_dragYOffset`, `UIScrollbar.cs:126-149`): `Some(offset)` while the
    /// handle is held.
    pub(crate) debug_commands_scroll_drag: Option<f32>,
    /// `UIDebugCommandsList`'s Back-panel hover-sound latch (`FadedMouseOver`
    /// fires sound 12 once per hover edge, `UIDebugCommandsList.cs:127-131`).
    pub(crate) debug_commands_back_sounded: bool,
    /// Whether the Back panel has completed a hover→out cycle (`FadedMouseOut`
    /// sets its `(63,82,151)*0.8` restore; before the first out it keeps the
    /// `UIPanel` default `*0.7`, `UIDebugCommandsList.cs:134-138`).
    pub(crate) debug_commands_back_faded: bool,
    /// The commands list's scrollbar handle hover latch
    /// (`UIScrollbar._isHoveringOverHandle`, `UIScrollbar.cs:116-121`).
    pub(crate) debug_commands_handle_hover: bool,
    /// The magnifier / cancel `UIImageButton` hover latches
    /// (`UIImageButton.MouseOver` → sound 12, `UIImageButton.cs:58-62`;
    /// `UIWrappedSearchBar.cs:149,167-170`).
    pub(crate) debug_commands_search_button_hover: bool,
    pub(crate) debug_commands_cancel_hover: bool,
    /// A08-0034 — `UserInterface` `LastDown` for the debug-commands list's
    /// left/right buttons (`UserInterface.cs:236-256`): the element latched
    /// on the press; the `OnLeftClick`/`OnRightClick` handlers run on the
    /// release only while the pointer is still inside it.
    pub(crate) debug_commands_click_left: Option<ui::debug_commands::Click>,
    pub(crate) debug_commands_right_down: bool,
    /// `UIDebugLoadoutsList`'s overlay state (W4-d85 row 8) — opened by
    /// `/loadouts` (`ToolkitDebugCommands.cs:884-889`). The entries load
    /// at the open (`PopulateLoadouts`, `UIDebugLoadoutsList.cs:134-145`).
    pub(crate) debug_loadouts_open: bool,
    pub(crate) debug_loadouts: Vec<ui::debug_loadouts::LoadoutEntry>,
    /// The loadouts search bar's contents — seeded from the static
    /// `_lastSearch` at the open (`:85`).
    pub(crate) debug_loadouts_search: String,
    /// `UIDebugLoadoutsList._lastSearch` (`:20`) — static across opens.
    pub(crate) debug_loadouts_last_search: String,
    pub(crate) debug_loadouts_scroll: f32,
    /// The loadouts list's scrollbar drag latch — the commands twin.
    pub(crate) debug_loadouts_scroll_drag: Option<f32>,
    /// `UIDebugLoadoutsList`'s hover-sound latches — the commands twin
    /// (`UIDebugLoadoutsList.cs:121-126` Back `FadedMouseOver` sound 12,
    /// `UIImageButton.cs:58-62` magnifier, `UIWrappedSearchBar.cs:167-170`
    /// cancel button, `UIScrollbar.cs:116-121` handle enter edge).
    pub(crate) debug_loadouts_back_sounded: bool,
    /// Whether the loadouts Back panel has completed a hover→out cycle
    /// (`FadedMouseOut` sets its `(63,82,151)*0.8` restore,
    /// `UIDebugLoadoutsList.cs:128-132`, A08-0321).
    pub(crate) debug_loadouts_back_faded: bool,
    pub(crate) debug_loadouts_handle_hover: bool,
    pub(crate) debug_loadouts_search_button_hover: bool,
    pub(crate) debug_loadouts_cancel_hover: bool,
    /// A08-0035 — the loadouts list's `UserInterface` `LastDown` pair, the
    /// commands twin.
    pub(crate) debug_loadouts_click_left: Option<ui::debug_loadouts::Click>,
    pub(crate) debug_loadouts_right_down: bool,
    /// The Advanced tab's Everything-icon glitch walker
    /// (`WorldSeedOption_Everything.ProvideUIElement`'s closure state) —
    /// fresh per `UIWorldCreationAdvanced` ctor, ticked once per UI update
    /// while the screen is live (W4-d85 doc-sweep).
    pub(crate) world_advanced_glitch: ui::world_creation_advanced::EverythingGlitch,
    /// The Select World list's per-card icon animation state — the Zenith
    /// cards' `UpdateGlitchAnimation` walkers and the `UICyclingImage` frame
    /// counter, reset when `UpdateWorldsList` rebuilds the cards
    /// (`App::resort_worlds`) and ticked once per UI update while the screen
    /// is live (`app/frame.rs`).
    pub(crate) world_icon_state: ui::world_select::WorldIconState,
    /// L2-8 — the secret-seeds list's Back restores the SAME
    /// `UIWorldCreationAdvanced` instance (`UIWorldCreationAdvancedSecretSeeds
    /// List.cs:386-391`), so its glitch walker must not restart. Set by the
    /// `SecretSeedsBack` flow hop and consumed by [`App::enter_front`].
    pub(crate) world_advanced_keep_glitch: bool,
    /// K9-6 — the publish-info form's Back/Publish restore the SAME
    /// `UIWorkshopSelect*ToPublish` instance (`AWorkshopPublishInfoState.cs:
    /// 604-605`), whose `UIScrollbar.ViewPosition` survives `PopulateEntries`
    /// (only clamped, `UIScrollbar.cs:72-78`). Set by the
    /// `WorkshopPublishInfoBack`/`Publish` flow hop and consumed by
    /// [`App::enter_front`] so `state.scroll` is not zeroed on the return.
    pub(crate) publish_list_keep_scroll: bool,
    /// `Main.IssueReporter` (`Main.cs:2169`, created `:10832`) — the
    /// general issue log the reports page reads (`OpenReportsMenu`,
    /// `Main.cs:53796-53807`). Empty in the port: the only non-Steam producer is
    /// the resource-pack music failure, which has no pipeline here.
    pub(crate) issue_reporter: ui::reports::GeneralIssueReporter,
    /// `Main.IssueReporterIndicator` (`Main.cs:1813`, created `:67043`) —
    /// the menu-tail button that opens the reports page
    /// (`IssueReportsIndicator.cs:10-80`, drawn at `Main.cs:51886`).
    /// Never shows in the port: its only non-Steam trigger is the same
    /// resource-pack music failure (W4-d85 FINAL).
    pub(crate) issue_indicator: ui::reports::IssueIndicator,
    /// The four category toggles, all on at `OnActivate`
    /// (`UIAchievementsMenu.InitializePage`'s `SetState(value: true)`).
    pub(crate) achievements_categories: [bool; 4],
    /// The scrollbar's drag latch (`UIScrollbar._isDragging`/`_dragYOffset`,
    /// `UIScrollbar.cs:126-149`): `Some(offset)` while the handle is held.
    pub(crate) achievements_scroll_drag: Option<f32>,
    /// A08-0192 — `UserInterface` `LastDown` for the achievements state
    /// (`UserInterface.cs:236-256`): the element latched on the press; the
    /// `OnLeftClick` handlers (`GoBackClick` / `FilterList`) run on the release
    /// only while the pointer is still inside it.
    pub(crate) achievements_click_left: Option<ui::achievements::Click>,
    /// The Back panel's hover-sound latch (`FadedMouseOver` fires sound 12
    /// once per hover edge, `UIAchievementsMenu.cs:150-155`).
    pub(crate) achievements_back_sounded: bool,
    /// Whether the Back panel has completed a hover→out cycle (`FadedMouseOut`
    /// sets its `(63,82,151)*0.8` restore; before the first out it keeps the
    /// `UIPanel` default `*0.7`, `UIAchievementsMenu.cs:157-161`).
    pub(crate) achievements_back_faded: bool,
    /// The scrollbar handle's hover latch (`UIScrollbar._isHoveringOverHandle`,
    /// `UIScrollbar.cs:25`/`:113-120`): sound 12 fires on the false→true edge,
    /// and `DrawSelf`'s handle tint reads `dragging || hovering` (`:122`).
    pub(crate) achievements_handle_hover: bool,
    /// `InGameNotificationsTracker._notifications`
    /// (`UI/InGameNotificationsTracker.cs:13`) — the achievement-unlock
    /// popups (S1-E-26 wave A). The `OnAchievementCompleted` subscriber
    /// (`AddCompleted`, `:75-81`) appends here; `Update` (`Main.cs:17320`)
    /// ticks it and `DrawInterface_13_AchievementCompletePopups`
    /// (`Main.cs:45943-45947`, body `:47376-47379`) draws it.
    pub(crate) notifications: ui::notifications::NotificationsTracker,
    /// The modern crafting panel, open alongside the inventory
    /// (`NewCraftingUI`, `Main.cs:41706-41709`); `TR_NOCRAFT=1` hides it,
    /// `TR_CRAFT=1` forces it on.
    pub(crate) crafting_open: bool,
    /// `Main.InGuideCraftMenu` (`Main.cs:1941`): the Guide's reverse-craft menu.
    /// Set by `NPCChatText_GuideReverseCrafting` (`Main.cs:41099-41111`), cleared
    /// when a chest/shop opens, the talkNPC clears, the reforge menu opens
    /// (`Main.cs:42778-42783`), the inventory closes (`Main.cs:46902-46909`) or
    /// a station filter switch (`NewCraftingUI.cs:946-951`); the port's
    /// `App.guide_item` is `Main.guideItem`.
    pub(crate) in_guide_craft_menu: bool,
    /// The world chest item stores (`Main.chest[]`'s `Chest.item`) the
    /// crafting reads; the chest UI/storage fills it (`M3-CHEST-UI`,
    /// `M6-SAVE-2`) — in-memory for now.
    pub(crate) world_chests: Vec<craft::WorldChest>,
    /// `ChestUI.StartingRowForDrawing` (`ChestUI.cs:52`): the chest grid's top
    /// visible row, clamped per frame by the draw and by the wheel scroll.
    pub(crate) chest_scroll_row: i32,
    /// `ChestUI.ButtonScale` (`ChestUI.cs:48`; the static ctor's `new
    /// float[7]` starts at 0.0, `:1306`): the text buttons' scale animation —
    /// the rename pair (5/6) draws in phase 3, the LootAll family (0-4) is
    /// M3-STORE-2's.
    pub(crate) chest_button_scales: [f32; ui::chest::BUTTON_COUNT],
    /// `ChestUI.ButtonHovered` (`ChestUI.cs:50`).
    pub(crate) chest_button_hovered: [bool; ui::chest::BUTTON_COUNT],
    /// `Main.stackSplit` (`Main.cs:1794`): the slot stack-split's repeat
    /// cooldown — 0 idle, >1 gating the next transfer (`ItemSlot.cs:1700`).
    /// Ticked per drawn frame by `app::frame` (the `:63466-63505`
    /// idle-install/accelerator/decay cluster).
    pub(crate) stack_split: i32,
    /// `Main.quickCraftStackSplit` (`Main.cs:1796`): armed by the gamepad
    /// quick-craft instructions (`ItemSlot.cs:4562-4569`, requires the Grapple
    /// trigger) and cleared when both mouse buttons are up without the Grapple
    /// trigger (`Main.cs:64177-64187`). Dead today (the port has no gamepad
    /// craft path), carried so the decay keeps the C# shape.
    pub(crate) quick_craft_stack_split: bool,
    /// `Main.stackDelay` (`Main.cs:1802`): the repeat delay between
    /// right-click transfers, decaying 7 → 2 by the accelerator ladder.
    pub(crate) stack_delay: i32,
    /// `Main.stackCounter` (`Main.cs:1798`): frames toward the next
    /// `stackDelay` decay step.
    pub(crate) stack_counter: i32,
    /// `Main.superFastStack` (`Main.cs:1804`): extra items per frame once the
    /// delay bottoms out (~2 s of holding).
    pub(crate) super_fast_stack: i32,
    /// `Main.timesTriedToFastStack` (`Main.cs:1800`).
    pub(crate) times_tried_to_fast_stack: i32,
    /// `Main.cursorOverride` (`Main.cs:2047`): the hovered slot's
    /// alternate-click cursor — 3 favourite, 6 trash, 8 transfer from the
    /// chest, 9 transfer to it, 10 sell (`ItemSlot.cs:213-218`) — or −1.
    /// Reset per interface frame (`Main.cs:44941`), set by the hover
    /// evaluation (`ItemSlot.cs:599-627`); the override texture draw landed
    /// W4-e19 (`ui::cursor::draw_override`, `Main.cs:45269-45310`).
    pub(crate) cursor_override: i32,
    /// `Main.defaultChestName` (`Main.cs:1753`) — the tile default captured
    /// at the rename keyboard's open (`IngameFancyUI.cs:103-123`); the
    /// submit's empty-if-default read (`ChestUI.cs:849-852`).
    pub(crate) chest_default_name: String,
    /// `Main.instance.textBlinkerCount/State` (`Main.cs:2287-2289`) — the
    /// chest-panel name editor's caret blinker (`ui::chest::TextBlinker`).
    pub(crate) text_blinker: ui::chest::TextBlinker,
    /// `NPCChatPanel.textBlinkerCount/State` (`NPCChatPanel.cs:20-22`,
    /// `:256-260`) — the NPC/sign dialog panel's own private caret blinker,
    /// separate from `Main.instance.textBlinkerCount/State` (`text_blinker`).
    /// A08-0369.
    pub(crate) npc_chat_blinker: ui::chest::TextBlinker,
    /// The coin cells' display-state machine (`CoinSlot.cs`, S1-H-9): the
    /// entry arrays the vanilla carries as statics, owned by the App.
    pub(crate) coin_slot: crate::ui::coin_slot::CoinSlotState,
    /// `ItemSlot._customCurrencyForSavings` (`ItemSlot.cs:308`, init −1
    /// `:363`): the savings display's currency latch. `UpdateInterface`
    /// (`:516-521`) resets it when the inventory closes or the talk ends;
    /// `MouseHover` (`:3177`) stamps the hovered item's
    /// `shopSpecialCurrency` — a shop medal row latches 0, every plain
    /// item −1 (`draw_hud`'s hover stamps).
    pub(crate) custom_currency_for_savings: i32,
    /// `NPC.RevengeManager._markers` (`NPC.cs:6437`, `CoinLossRevengeSystem
    /// .cs:315`): the cached coin carriers. Session-only — cleared on the
    /// world unload (the vanilla never saves them).
    pub(crate) revenge_markers: Vec<crate::revenge::RevengeMarker>,
    /// `CoinLossRevengeSystem._gameTime` (:382-389) — the revenge clock.
    pub(crate) revenge_tick: u64,
    /// `CoinLossRevengeSystem._uniqueIDCounter` (`:18`) — the monotonic
    /// marker id counter (`_uniqueIDCounter++`, `:90`).
    pub(crate) revenge_next_id: u64,
    /// Main menu; `None` while playing.
    pub(crate) menu: Option<menu::Menu>,
    /// `Main.menuMode == 888`'s half of the single-mode invariant
    /// (`Main.cs:51059-51069`): exactly one of `front` and `menu` is `Some` —
    /// the draw site picks `front` first, then `menu`, and every navigation
    /// sets/clears both sides through [`app::flow::next_flow_state`]'s table
    /// (Review Focus 1).
    pub(crate) front: Option<FrontScreen>,
    /// `UICharacterCreation.BackupConfirmationState` (`UICharacterCreation.cs:
    /// 152`, parked at `:1215`): the screen menuMode 40's No branch restores.
    /// `None` except across a discard confirm.
    pub(crate) front_backup: Option<FrontScreen>,
    /// `_characterSelectMenu`'s card list — `OnActivate`'s `LoadPlayers` +
    /// `UpdatePlayersList` (`UICharacterSelect.cs:135-157`).
    pub(crate) players: Vec<ui::save_list::PlayerEntry>,
    /// `_worldSelectMenu`'s card list (`UIWorldSelect.cs:137-166`).
    pub(crate) worlds: Vec<ui::save_list::WorldEntry>,
    /// The port's not-ported notice for front-screen clicks whose target
    /// lands with Tasks 6-8 (ours, like `Menu.hint`).
    pub(crate) front_hint: Option<String>,

    /// Bug 17: the front-end hover edge — the framework element id the pointer
    /// sat on last frame (`None` = outside), so `FadedMouseOver`'s menu tick
    /// fires once per enter (`UICharacterSelect.cs:124`,
    /// `UIWorldSelect.cs:126`).
    pub(crate) front_hover_hit: Option<u32>,
    /// A08-0209 — `UIWorldListItem._buttonLabel`'s `UI.SeedCopied` latch
    /// (`SeedButtonClick`, `UIWorldListItem.cs:452-456`): the card whose seed
    /// button was clicked, cleared on that button's `ButtonMouseOut`
    /// (`:132-133,321-324`) and on every flow hop. `None` = no label.
    pub(crate) world_seed_copied: Option<usize>,
    /// `Main.mouseLeft`'s port for the front screens (`Main.cs:51101`'s role):
    /// held between the press and release events while `front` is live — the
    /// creation screen's HSL sliders drag off it, like the menu's value bars.
    pub(crate) front_mouse_down: bool,
    /// The two list screens' `UIScrollbar.ViewPosition` (`UIList.cs:181` lifts
    /// `_innerList.Top` by it every draw): the scrolled px of the live
    /// `UIList`, clamped into `[0, maxViewSize - viewSize]` wherever it is
    /// written (`UIScrollbar.cs:45`/`:75`). Reset on every `SetState`
    /// (`UserInterface.cs:295-299` builds fresh elements), except the two
    /// singleton select screens, whose own `ViewPosition` survives re-entry
    /// (`Main._characterSelectMenu`/`_worldSelectMenu`, `Main.cs:66793-66794`).
    pub(crate) front_scroll: f32,
    /// `UIList.DrawSelf`'s `_innerList.Top.Set(0f - GetValue())` snapshot
    /// (`UIList.cs:179-186`, a11-cs-02-5): the offset the LAST draw used, which
    /// `UserInterface.Update`'s hit-tests (`:206`) must read — the row rects
    /// only move during the Draw, so a click/hover in the same frame as a wheel
    /// notch or a bar drag is tested against the previously drawn offset. Only
    /// the input side ([`Layout::with_drawn_scroll`], `flow.rs::select_layout`)
    /// reads it; the draw keeps `front_scroll`.
    pub(crate) front_scroll_drawn: f32,
    /// `UICharacterSelect._scrollbar.ViewPosition` across re-entry — the C#
    /// menu is a singleton (`Main.cs:66793`), so the scrollbar is NOT rebuilt
    /// when the screen is opened again (B3).
    pub(crate) char_select_scroll: f32,
    /// `UIWorldSelect._scrollbar.ViewPosition` across re-entry — same
    /// singleton retention as [`Self::char_select_scroll`] (B3).
    pub(crate) world_select_scroll: f32,
    /// `UIScrollbar._isDragging` + `_dragYOffset` (`UIScrollbar.cs:23`/`:27`):
    /// `Some(offset)` while the handle is dragged, so the pointer's grab point
    /// inside the handle is kept (`:134-135`). `LeftMouseUp` clears it
    /// (`:145-149`).
    pub(crate) front_scroll_drag: Option<f32>,
    /// `UIScrollbar.DrawSelf`'s `_isHoveringOverHandle` latch for the two select
    /// list screens (`UIScrollbar.cs:116-121`; A08-0298): the bar's identity is
    /// its whole 20x546 rect, but sound 12 fires only when this latch goes
    /// false->true on the handle rectangle.
    pub(crate) front_scroll_handle_hover: bool,
    /// Which list the `front_scroll_drag` latch belongs to on the two-list
    /// pack-selection screen (`UIResourcePackSelectionMenu`'s
    /// `_availablePacksList`/`_enabledPacksList`): `false` = available (left),
    /// `true` = enabled (right). The single-list screens ignore it.
    pub(crate) front_scroll_drag_enabled: bool,
    /// `Main.PendingPlayer`'s recorded twin — `FinishCreatingCharacter`'s
    /// `PlayerFileData.CreateAndSave` + `Main.LoadPlayers` port: the created
    /// draft feeds the implicit session entry's name/difficulty
    /// (`UICharacterCreation.cs:1704-1711`; no `.plr` writer — documented).
    pub(crate) session_draft: Option<ui::char_creation::NewPlayerDraft>,
    /// W4-f44 SEAL — `Main.ActivePlayerFileData` (`Main.cs:68057`
    /// `data.SetAsActive()` at `SelectPlayer` → `IO/PlayerFileData.cs:62-66`): the played card's `.plr`
    /// path, parked by `CharPlay` and re-read by the world swap's fresh
    /// `App::new` (the character-load hydration, research/132 §2c/§4).
    /// `None` keeps the implicit session character (the boot default).
    pub(crate) play_player: Option<PathBuf>,
    /// `Main.menuServer` (`Main.cs:1959`): the "Host & Play" intent. The lobby
    /// Join page's `UI.New` host stand-in (`Action::HostAndPlay` →
    /// `begin_host_and_play`, DEVIATION c0753 —
    /// `UIMultiplayerLobby.cs:1524-1534`, `NewWorldClick`) sets it;
    /// `SelectPlayer` then skips the join-input page and routes to the world
    /// select (`:66234-66238`). The port's `WorldPlay` opens the password page
    /// instead of launching directly.
    pub(crate) menu_server: bool,
    /// `Main._pendingCharacterSelect` (`Main.cs:399`, set by mode 12
    /// `Main.cs:52047-52054` and `UIMultiplayerLobby.GoBackClick`
    /// `UIMultiplayerLobby.cs:1543-1551` to `OpenMPLobbyUI_SetJoinPage`): the
    /// port parks the pending callback as a flag on the character select.
    /// `CharPlay` consumes it (`SelectPlayer`, `Main.cs:68058-68063` — sound 10
    /// then `OpenMPLobbyUI_SetJoinPage`, `Main.cs:53754-53759`) and opens the
    /// lobby Join page's stand-in (`Page::Multiplayer`) instead of the world
    /// select. Cleared by `CharBack` (mode 0 clears it, `Main.cs:50245`),
    /// `begin_singleplayer` (`:50264`) and `begin_host_and_play`.
    pub(crate) pending_mp_join: bool,
    /// Port-only selector for the Host-&-Play deferral: the world play parks
    /// the selected file on [`App::host_world`] and opens the vanilla
    /// `menuMode = 30` password page (`UIWorldListItem.cs:368-375`) WITHOUT
    /// calling `WorldGen.playWorld`. The submit (`Main.HostAndPlay`,
    /// `Main.cs:51972-52018`) is where the port loads the world and starts the
    /// server, so the selection pages never swap the background or spawn a
    /// character before the password stage.
    pub(crate) host_pending: bool,
    /// The world selected by the Host-&-Play world play, parked until the
    /// password submit (`Action::Host` → [`App::start_hosting`]) loads and
    /// hosts it (`UIWorldListItem.cs:368-375`: `_data.SetAsActive()` +
    /// `menuMode = 30`, no `playWorld`; `Main.cs:51972-52018`'s
    /// `serverLoadWorld` then `Netplay.StartServer`). `None` for a direct
    /// host (the boot world) and for single-player.
    pub(crate) host_world: Option<PathBuf>,
    /// `PlayerInput.SettingsForUI.ShowGamepadHints`'s port stand-in: the
    /// keyboard's two-layer gate (`UIVirtualKeyboard.cs:675-678`) — false
    /// without a gamepad, so the desktop `outerLayer2` draws (Review Focus 6);
    /// `TR_VK_GRID=1` overrides it for screenshots (the plan Task 6 hook).
    pub(crate) vk_grid: bool,
    /// `config.json` options edited by the settings screens.
    pub(crate) settings: settings::Settings,
    /// The world the front end selected on Play (`UIWorldListItem.PlayGame`
    /// → `Main.LoadWorld`, BUG-04): the file the world swap loads at the next
    /// frame boundary. `None` while no world is pending.
    pub(crate) play_world: Option<PathBuf>,
    /// S1-E-17: the live world-generation job (`WorldGen.CreateNewWorld`'s
    /// task + the `WorldGenerator.CurrentController`/`CurrentGenerationProgress`
    /// statics, `WorldGenerator.cs:398-400`). `Some` while `FrontScreen::WorldLoad`
    /// is up; the frame polls it and the completion tail hops to the world
    /// select (`worldGenCallback`, `WorldGen.cs:6599-6602`).
    pub(crate) world_gen_job: Option<worldgen_job::WorldGenJob>,
    /// K5-10 — `UIWorldSelect.NewlyGeneratedWorld` (`UIWorldSelect.cs:20`):
    /// the path of the world this session just created, so its card draws the
    /// `IconNewlyGenerated` badge and sorts first (`:168-175`). Cleared on
    /// leaving the world select (the C# `OnDeactivate`, `:148-151`).
    pub(crate) newly_generated_world: Option<PathBuf>,
    /// S1-E-17: the capture-mode singleton (`CaptureManager.Instance`,
    /// `CaptureManager.cs:10`, `:110-113`). The interface + camera state
    /// machines; the GPU render half is the S1-G-13 seam. `update_scene`
    /// reads `is_capturing()` for the `Main.UpdateSceneMetrics` gate
    /// (`Main.cs:62518-62521`).
    pub(crate) capture: crate::capture::CaptureManager,
    pub(crate) player_name: String,
    pub(crate) net: NetRole,
    /// Players of other machines streaming from the host/client.
    pub(crate) remote_players: HashMap<u32, net::PlayerNet>,
    /// Our id assigned by the host (0 while hosting).
    pub(crate) local_id: u32,
    /// A03-0126 / `Main.player[slot].nearbyActiveNPCs` (`NPC.cs:78852-78880`,
    /// `Main.cs:18180-18183`): the previous `UpdateWorld_NPCs` `CheckActive`
    /// census per player slot (`local_id` + `remote_players` keys), zeroed at
    /// the pass head and read by the NEXT tick's `SpawnNPC` (which runs before
    /// `UpdateWorld_NPCs`). Absent = 0.0.
    pub(crate) nearby_active_npcs: HashMap<u32, f32>,
    pub(crate) net_timer: f32,
    /// The client handshake state — `Netplay.Connection.State`
    /// (`Netplay.cs:469-543`); stays at 0 while hosting.
    pub(crate) net_state: i32,
    /// The `10 TileBlock` sections buffered while the host streams the world,
    /// applied in order at `49 InitialSpawn` (the C#'s section stream,
    /// `MessageBuffer.cs:812-841`).
    pub(crate) net_pending_sections: Vec<net::TileBlock>,
    /// The `7 WorldInfo` header, held until the blob completes the install.
    pub(crate) net_info: Option<net::WorldInfo>,
    /// A09-0121: `Main.maxNetPlayers` (`MessageBuffer.cs:4605`) — stored from
    /// the `163 ServerInfo` frame; 255 is the C# default (`Main.cs:1114`).
    pub(crate) server_max_net_players: u8,
    /// A09-0121: `Main.ServerHasRemoteIP` + `ServerRemoteIP`/`ServerRemotePort`
    /// (`MessageBuffer.cs:4607-4612`): `Some((address, port))` when the
    /// `163 ServerInfo` carried the mapped external endpoint.
    pub(crate) server_remote_endpoint: Option<(String, i32)>,
    /// A09-0122: `Main.player[slot].UserData` (`PlatformUser`,
    /// `MessageBuffer.cs:4633`) — the `164 PlayerPlatformInfo` store.
    pub(crate) platform_users: HashMap<u8, net::PlayerPlatformInfo>,
    /// The `9 Status` load-progress line (`Netplay.cs:526-540`'s StatusText).
    pub(crate) net_status_text: String,
    pub(crate) net_status_max: i32,
    pub(crate) net_status_count: i32,
    /// `Netplay.Connection.ServerSpecialFlags` (`RemoteServer.cs:29-33`): the
    /// `9 Status` trailing flags (bit 0 `HideStatusTextPercent`, bit 1
    /// `StatusTextHasShadows`) — `MessageBuffer.cs:928-933`.
    pub(crate) net_status_flags: u8,
    /// The last received frame stamp — the client-side `TimeOutTimer`
    /// (`Main.cs:64540-64544`).
    pub(crate) net_last_recv: Instant,
    /// A disconnect ran inside `poll_net`'s dispatch: the swapped-out role
    /// must not be restored afterwards (the `mem::replace` borrow dance has
    /// no other way to say "the handlers changed the role").
    pub(crate) net_dropped: bool,
    /// A09-0016: the live `Main.netMode` (`role_net_mode`) while `poll_net`
    /// dispatches `host_event`/`client_event` with `self.net` swapped to
    /// `NetRole::Off`; `bug_net::app_net_mode` reads this first.
    pub(crate) net_dispatch_mode: Option<u8>,
    /// A09-0017: `Player.unacknowledgedTeleports` per slot on the host
    /// (`NetMessage.cs:1114-1117`, `MessageBuffer.cs:1050-1054`): bumped by
    /// each kind-0 `65` broadcast (except the ignored sender) and cleared by
    /// the client's kind-3 ack (`:3111-3114`).
    pub(crate) net_unacked_teleports: HashMap<u32, u32>,
    /// The client's NPC slots keyed by the host's slot index (the `23`
    /// store — the C#'s `Main.npc[]` on a client). Rebuilt into `npcs` in
    /// slot order for the render.
    pub(crate) net_npcs: HashMap<u32, crate::npc::Npc>,
    /// Set when the npc store changed and `self.npcs` must be rebuilt.
    pub(crate) net_npcs_dirty: bool,
    /// `NPC.pendingDamages` (`NPC.cs:6159`, `new List<PendingDamage>()` at
    /// `:95178`) — the CLIENT's predicted-strike queue the `162 DamageNPCAck`
    /// pops FIFO (`NPC.AckDamage`, `:90703-90713`). A client strike pushes
    /// an entry (`PushPendingDamage`, `:90672-90685`), the landed damage
    /// folds in (`AddStrikeDamage`, `:90687-90693`), and the `23` reader
    /// subtracts the pending sum from the wire life (`GetPendingDamage`,
    /// `:90715-90727`, `MessageBuffer.cs:1668-1676`). W4-g51 id-162.
    pub(crate) net_pending_damages: Vec<crate::app::net_npc_sync::PendingDamage>,
    /// `Player.tileEntityAnchor` (`Player.cs:2912`,
    /// `DataStructures/PlayerInteractionAnchor.cs`) for every player slot —
    /// the `122 RequestTileEntityInteraction` Set/Clear store
    /// (`MessageBuffer.cs:3942-3977`). Keyed by player id →
    /// `(interactEntityID, X, Y)`; absent = `Clear()` (-1). The host's
    /// `TileEntity.IsOccupied` scan (`TileEntity.cs:221-234`) reads it.
    /// W4-g51 FINAL id-122.
    pub(crate) net_te_anchors: HashMap<u8, (i32, i32, i32)>,
    /// S1-I-4d: the per-NPC `netSpam` throttle state keyed by the stable
    /// `Npc.uid` (`NPC.cs:6133-6149`). The C# keeps it on the NPC; the port's
    /// Vec compacts on death, so the state rides the uid, not the index.
    pub(crate) net_npc_states: HashMap<u32, crate::app::net_npc_sync::NpcNetState>,
    /// S1-I-4d: the `NpcSend` outbox the 60 Hz NPC cadence fills
    /// (`net_npc_sync::update_network_code`), tagged with the sender's uid so
    /// the 10 Hz drain resolves it to the current (post-compaction) slot.
    /// Replaces the old whole-set 10 Hz broadcast.
    pub(crate) net_npc_outbox: Vec<(u32, crate::app::net_npc_sync::NpcSend)>,
    /// S1-I-4d: despawn `23` bodies the cadence queues when a uid it knew is no
    /// longer in `npcs` (`NPC.cs:90385-90392`'s `life <= 0` arm, `:77991-77998`'s
    /// timeLeft arm). The host's Vec compacts on death, so the cadence — not the
    /// removed slot — emits the priority despawn.
    pub(crate) net_npc_despawns: Vec<net::NpcInfo>,
    /// S1-I-4d: uid → the wire slot index it last occupied (the despawn body's
    /// `slot`, resolved before compaction shifts the Vec).
    pub(crate) net_npc_uid_slot: HashMap<u32, u32>,
    /// S1-I-4d: uid → the last `23` body the cadence saw (the change-detect
    /// producer's reference + the despawn body's kind/position source).
    pub(crate) net_npc_last_info: HashMap<u32, net::NpcInfo>,
    /// S1-I-4d: the projectile cadence engine (`net_proj_sync::ProjSync`),
    /// replacing `netglue::projectile_sync_plan`'s 10 Hz diff. Its per-slot
    /// `netSpam` budget is the C#'s (`Projectile.cs:17210-17244`).
    pub(crate) proj_sync: crate::app::net_proj_sync::ProjSync,
    /// S1-I-4d: the `ProjSend` outbox the 60 Hz projectile cadence fills;
    /// `net_tick` drains it through the existing `27`/`29` wires.
    pub(crate) net_proj_outbox: Vec<crate::app::net_proj_sync::ProjSend>,
    /// S1-I-4d interim producer: the last `27` body per local key. The C#'s
    /// `netUpdate = true` comes from 337 AI sites (unwired); until they land,
    /// a state change vs this reference arms `ProjSync::mark_dirty`, and a
    /// vanished key emits the `29` kill. The send BUDGET is the faithful
    /// `ProjSync` (`Projectile.cs:17210-17244`), not this diff.
    pub(crate) net_proj_prev: HashMap<i32, net::ProjectileState>,
    /// S1-I-4d: the NPC/projectile cadence's 60 Hz accumulator. The C# runs
    /// `UpdateNetworkCode` per `UpdateNPC` (`NPC.cs:90513`) and the projectile
    /// budget per `Projectile.Update` (`Projectile.cs:17210`); the port steps
    /// both decision layers once per fixed step here, then drains the outboxes
    /// on the 10 Hz `net_tick` below.
    pub(crate) net_sync_cadence_timer: f32,
    /// c1898: the client's pre-gate `TrySyncingMyPlayer` cadence (`Main.cs:
    /// 17465-17468`) accumulator (`client_player_presync`).
    pub(crate) net_player_presync_timer: f32,
    /// c1898: set by `client_player_presync` on a frame whose pre-gate pass
    /// ran; `net_tick` consumes it and skips its step-gated player cadence
    /// copy for that frame (direct net-only test pumps leave it false and
    /// keep the step-gated cadence).
    pub(crate) net_player_presync_done: bool,
    /// W4-d100: the remote-entity smoothing's own 60 Hz accumulator — the
    /// C# runs `Player.UpdateNetOffset` once per `Player.Update`
    /// (`Player.cs:28172`, `Main.cs:17824-17857`'s fixed-step walk) and
    /// `NPC.UpdateNetOffset` once per `UpdateNPC`; the port steps both on
    /// this timer (`net_interp_tick`), never per render frame.
    pub(crate) net_interp_timer: f32,
    /// `NPC.offSetDelayTime` (`NPC.cs:6658`, starts at 60; `ResetNetOffsets`
    /// `:91529-91536` sets 180 from `Main.BlackFadeCameraTeleport`): while
    /// > 0 the client's `UpdateNetOffset` zeroes every NPC `netOffset`.
    pub(crate) npc_offset_delay_time: i32,
    /// The host's per-slot NPC bookkeeping: `(kind, generation)` — the
    /// generation bumps on a kind change so the client recreates the slot
    /// (`MessageBuffer.cs:1602-1613`'s test).
    pub(crate) net_npc_gen: HashMap<u32, (u32, u32)>,
    /// The client's item drops keyed by the host slot index (the `21` store).
    pub(crate) net_items: HashMap<i16, crate::item::ItemDrop>,
    /// Set when the item store changed and `self.items` must be rebuilt.
    pub(crate) net_items_dirty: bool,
    /// The host's last-sent `21` state per slot — the change-detection diff.
    pub(crate) net_item_last: HashMap<i16, net::ItemState>,
    /// A03-0130: the host's pending `88 ItemTweaker` tint sends queued by the
    /// `CommonCode.ModifyItemDropFromNPC` port (`spawn_loot_in_batch`).
    /// `net_tick` drains it right AFTER the `21 ItemState` diff, so a client's
    /// slot store exists when the `88` lands (`NetMessage.SendData(88, -1,
    /// -1, null, itemIndex, 1f)`).
    pub(crate) net_item_tweaks_outbox: Vec<net::ItemTweaker>,
    /// A10-0038: the host's pending `90 SpawnInstancedItem` sends queued by
    /// the `CommonCode.DropItemLocalPerClientAndSetNPCMoneyTo0` port
    /// (`spawn_loot_in_batch`): `(player slot, body)` per eligible active
    /// player (`WorldItem.MakeInstanced`, `WorldItem.cs:337-342`). `net_tick`
    /// drains it with a targeted `server.send` to that player slot.
    pub(crate) net_instanced_outbox: Vec<(u8, net::ItemState)>,
    /// The client's `22 ItemOwner` reservations: slot → (reserver, hold ticks).
    pub(crate) net_reserved: HashMap<i16, (u8, u32)>,
    /// A09-0020: the host's per-slot `timeSinceTheItemHasBeenReservedForSomeone`
    /// (`Main.cs:66408-66422`) — the tick counter behind the 5-tick FindOwner
    /// (unreserved) and 300-tick revalidation (occupied) cadence. Missing = 0.
    pub(crate) net_reserved_age: HashMap<i16, i32>,
    /// `Main.countsAsHostForGameplay[Main.myPlayer]` (`Main.cs:1838`) for the
    /// LOCAL slot — the client-side analogue of the global array entry
    /// (`139 CountsAsHost` names the receiving client's own slot). The
    /// non-local slots live in `counts_as_host_slots` (a14-g20-3: no phantom
    /// `remote_players` peer entry).
    pub(crate) counts_as_host: bool,
    /// `Main.countsAsHostForGameplay[0..255]` (`Main.cs:1838`) — the client's
    /// per-slot view of `139 CountsAsHost` (`MessageBuffer.cs:4336-4342`).
    /// A non-local slot's flag lives here, not on a `remote_players` peer
    /// (an unjoined slot would otherwise create a phantom peer entry).
    pub(crate) counts_as_host_slots: [bool; 256],
    /// The client's last-sent `13 PlayerState` — the port's render-extension
    /// change test (position/anim/hp ride the wire body, not the C# clone).
    pub(crate) net_ps_last: net::PlayerState,
    /// The `13` body snapshotted at the DECISION tick (`a14-s01-3`): the C#
    /// writes `PlayerState` inline at every `SendData(13)`
    /// (`NetMessage.cs:452-518`), so the 10 Hz drain sends this instead of
    /// re-reading the live player (`player_sync_cadence` refreshes it once
    /// per tick, before the decisions run).
    pub(crate) net_controls_state: net::PlayerState,
    /// W4-c28: `Main.clientPlayer`'s port — the clone `TrySyncingInput` /
    /// `TrySyncingMyPlayer` compare against (`Main.cs:17545-17703`,
    /// `Player.cs:6852-6916`), updated by the `clientClone` tail.
    pub(crate) net_client_clone: crate::app::net_player_sync::ClientClone,
    /// W4-c28: the clone's `5`-diff reference — `(wire slot → (kind, stack,
    /// prefix, favorited))` (`Item.IsNetStateDifferent`'s four fields,
    /// `Player.clientCloneItem` `Player.cs:54517-54523`).
    pub(crate) net_clone_items: HashMap<i16, (u16, u32, u16, bool)>,
    /// W4-c28: the CLIENT's `Main.netPlayCounter` (`Main.cs:2151`; client
    /// `UpdateClient` `Main.cs:66341-66355`): ++ per 60 Hz tick, wrap
    /// `> 3600` (`:66342-66344`); `%420` → `13`, `%900` → `36/16/40`.
    pub(crate) net_client_counter: u32,
    /// W4-c28: the pending `PlayerSend` outbox the 60 Hz client cadence fills
    /// (`net_player_sync`); `net_tick` drains it through the existing wires.
    pub(crate) net_player_outbox: Vec<crate::app::net_player_sync::PlayerSend>,
    /// W4-d70 DOC-SWEEP: the local player's last-sent armour block
    /// (`PlayerItemSlotID.Armor0..19`) — the `5 PlayerInventory` diff the
    /// paladin peer loops' shield re-derivation reads on the other side.
    pub(crate) net_armor_last: [u16; 20],
    /// `Main.netPlayCounter` (`Main.cs:2151`; host server `UpdateServer`
    /// `Main.cs:66376-66381`): the host's per-tick server counter, `% 3600`
    /// wrap (`Main.cs:66377-66380`).
    pub(crate) net_play_counter: u32,
    /// `Main.lastItemUpdate` (`Main.cs:2155`; used `Main.cs:66389-66396`):
    /// the round-robin slot the 1 Hz `21` heartbeat walks.
    pub(crate) last_item_update: usize,
    /// The host slot id per client-npc index (the `28 NPCStrike` target and
    /// the `23` order), parallel to `npcs` on a joining client.
    pub(crate) net_npc_slots: Vec<u32>,
    /// The `154 Ping` round trip (`Net/Ping.cs`: the stopwatch restart point
    /// and the `_waitingForResponse` flag).
    pub(crate) net_ping_at: Option<Instant>,
    pub(crate) net_ping_waiting: bool,
    pub(crate) net_rtt_ms: u32,
    /// `Main._lastPingMousePosition` / `_lastPingMouseDownTime`
    /// (`Main.cs:377,379`): the double-click detector for the fullscreen
    /// map's ping (`:57002-57011` - two presses within 0.5 s and 2 px). A08-0183:
    /// the C# compares `gameTime.TotalGameTime.TotalSeconds` (unwrapped wall
    /// clock, unaffected by `GlobalTimerPaused`), so the port stores the
    /// `Instant` of the last press instead of the `% 3600` `anim_time`.
    pub(crate) last_ping_pos: Vec2,
    pub(crate) last_ping_at: Option<Instant>,
    pub(crate) join_target: Option<(String, String)>,
    /// A09-0351 — `Main.autoPass` (`Main.cs:2627`): the launch `-j` + present
    /// `-pass`/`-password` (even empty) answers `37 PasswordRequest` with `38`
    /// at once (`MessageBuffer.cs:2282-2285`) instead of opening the password
    /// page. Cleared by a manual join (`OnSubmitServerPort`, `Main.cs:53449`)
    /// and the wrong-password retry (`MessageBuffer.cs:241`).
    pub(crate) auto_pass: bool,
    /// Explored-tile minimap and full map (`M`).
    pub(crate) map: Option<map::WorldMap>,
    /// `Terraria.Map.MapUpdateQueue` (`MapUpdateQueue.cs`): the edit-side map
    /// refresh queues, drained per frame (`Main.cs:61862`).
    pub(crate) map_queue: map::MapUpdateQueue,
    /// `Main.sectionManager` (`Main.cs:399`, `WorldSections.cs:6-358`): the
    /// section grid the `Main.cs:61871-61879` reveal sweep walks under its
    /// 5 ms budget. Constructed at `WorldGen.cs:7150`'s truncating dims;
    /// the port's resident world arms every section loaded + framed.
    pub(crate) section_manager: crate::map_sections::MapSections,
    /// `DebugOptions.unlockMap` (`Testing/DebugOptions.cs:34`): 0 off,
    /// 1 the flat-255 section reveal, 2 the pretty falloff. The sweep's
    /// `:61873-61876` arm reads it; `:61880-61883` zeroes it once the
    /// sweep is exhausted and no refresh is pending.
    pub(crate) debug_unlock_map: i32,
    /// `Main.grabMapX`/`grabMapY`: the cursor anchor of an in-progress
    /// fullscreen-map drag (`Main.cs:55346-55354`).
    pub(crate) map_grab: Option<[f32; 2]>,
    /// c2081 — the raw fullscreen-map wheel detents queued since the last
    /// player update (`PlayerInput.ScrollWheelValue` accumulation,
    /// `PlayerInput.cs:877-902`); consumed once per tick by
    /// `App::flush_map_wheel_zoom`.
    pub(crate) map_wheel_pending: f32,
    /// A09-0229 — the hotbar wheel notches queued since the last player update
    /// (`PlayerInput.ScrollWheelDelta` sum, `PlayerInput.cs:902`); consumed
    /// once per tick by `App::flush_hotbar_wheel` so one frame's wheel events
    /// make ONE `selectedItemState.Select` (`Player.cs:32085-32090`).
    pub(crate) hotbar_wheel_pending: i32,
    /// `MinimapFrame.Update`'s hovered button (`MinimapFrame.cs:163`),
    /// resolved every frame in `handle_minimap_clicks` and consumed by the
    /// minimap branch's `draw_foreground`; `Some` also mirrors `:164`'s
    /// `Main.LocalPlayer.mouseInterface = true` (the mine/place suppression).
    pub(crate) minimap_hover: Option<ui::minimap::MinimapButton>,
    /// `MinimapFrame`'s persistent `IsHighlighted` latch across the frames the
    /// frame is not live (`MinimapFrame.cs:142-156`): `Update` is only called
    /// from `MinimapFrameManager.DrawTo` while the frame draws, so the three
    /// flags survive the gap and the first live frame compares the LAST
    /// hovered button — and only then plays sound 12 on a change (`:165-168`).
    /// `minimap_hover` above stays the live `mouseInterface` suppression
    /// (`:164`), which must not outlive the live frame.
    pub(crate) minimap_button_flag: Option<ui::minimap::MinimapButton>,
    /// `Main.mapStyle` (`Main.cs:898`, default 1): 0 = off, 1 = the minimap
    /// frame, 2 = the screen overlay — its tile pass + layer walk landed the
    /// D18 re-fold (research/84 §10.5) and the `:55626-55694` icon block the
    /// f29-tip landing (research/140 §11.1). Cycled by the inventory icon row
    /// (`Main.cs:41106-41120`, `handle_inventory_clicks`) and the `cMapStyle`
    /// key (Tab, `Player.cs:24949-24965`, `world_key`); a debug env var selects
    /// it for screenshots.
    pub(crate) map_style: i32,
    /// `Main.teamCooldown` (`Main.cs:1048`): ticks left before the PVP toggle
    /// and the team cells accept another change (`teamCooldownLen = 300`,
    /// `Main.cs:1050`). Decremented once per update (`Main.cs:17323-17325`).
    pub(crate) team_cooldown: i32,
    /// The `TR_PVP` pin resolved at boot ([`crate::env::pvp_icons`]) — held in a
    /// field so tests can open the PVP draw/click gates without touching the
    /// process environment (the pin is a `OnceLock`).
    pub(crate) pvp_icons_forced: bool,
    pub(crate) audio: audio::Audio,
    pub(crate) music: audio::MusicSystem,
    /// `Main.saveTime`'s stopped elapsed portion (`Main.cs:978` Stopwatch decl;
    /// `Main.cs:20017-20051` `DoUpdate_AutoSave`): the wall-clock autosave
    /// Stopwatch's battery while [`App::autosave_start`] is `None`
    /// (`Stopwatch.Stop` adds it, `Reset` zeroes it).
    pub(crate) autosave_elapsed: Duration,
    /// `Main.saveTime`'s running anchor (`None` = stopped); `Some` mirrors
    /// `Stopwatch.IsRunning` (`Main.cs:20017-20051`).
    pub(crate) autosave_start: Option<Instant>,
    /// Host&Play's folded 300 s toon arm fired since the last 600 s reset
    /// (c3628: clients save the toon every 300 s, the server world every 600 s).
    pub(crate) autosave_toon_done: bool,
    /// Wall-clock anchor for `Main.GlobalTimeWrappedHourly`
    /// (`Main.cs:17118-17121`): live frames derive `anim_time` from elapsed
    /// time mod 3600; `None` until the first live frame (the headless harness
    /// and `TR_SHOT` keep the deterministic dt sum).
    pub(crate) anim_clock_anchor: Option<Instant>,
    /// Stack carried on the cursor while the inventory is open (`Main.mouseItem`).
    pub(crate) mouse_item: ItemSlot,
    /// `Main.mouseItem.favorited` (`Item.cs:140`): the cursor stack's own
    /// favourite bit. The port keeps grid/coin/ammo favourites positionally
    /// in `favorite_slots` and the void vault's in `Player.vault_favorites`,
    /// so the cursor's bit is carried here across moves (`MouseItemSwap`
    /// `ItemSlot.cs:1227-1235`, `PickupItemIntoMouse` `:1706-1713`).
    pub(crate) mouse_favorited: bool,
    /// `Main.guideItem` — the crafting guide slot. `Player.cs:55725-55730`
    /// restores `_temporaryItemSlots[2]` here and
    /// `SaveTemporaryItemSlotContents` (`:55665`/`:55676-55679`) writes it
    /// back; `ClearPlayerTempInfo` (`:55753`) turns it to air.
    pub(crate) guide_item: ItemSlot,
    /// `Player.delayUseItem` (`Player.cs:1828`): the swap-drop sets it
    /// (`Player.cs:5187-5188`) so item use stays suppressed until the use
    /// button is released (`TriggersSet.cs:853-860`, applied at the
    /// `update_editing` head).
    pub(crate) delay_use_item: bool,
    /// `Player.releaseQuickMana` (`Player.cs:1752`): the quick-mana press
    /// latch (S1-P-i37). `Player.Update` (`:25012-25023`) fires `QuickMana`
    /// only while the latch stands (`if (releaseQuickMana) { QuickMana(); }
    /// releaseQuickMana = false;`) and re-arms it on an unheld tick (`else
    /// releaseQuickMana = true;`). The C# latch starts false (`Player.cs:1752`,
    /// a fresh `Player` is not ready to fire until an unheld tick has set it);
    /// this Rust field holds the INVERSE — the key's previous-tick state
    /// (true = not ready / key held last tick), read as
    /// `mana_key && !app.quick_mana_prev` in `world_sim/player.rs`. `App::new`
    /// and `app/flow.rs` seed it TRUE (not ready), matching a fresh C#
    /// `Player`: a key held on the very first tick does not fire until an
    /// unheld tick has armed it. (The QuickHeal twin `releaseQuickHeal`
    /// `Player.cs:1754` is `quick_heal_prev` below.)
    pub(crate) quick_mana_prev: bool,
    /// `Main.mouseNPCIndex` (`Main.cs:834`, default −1): the `Main.npc[]`
    /// slot whose head rides the cursor for a housing relocation; −1 with
    /// `mouse_npc_type == 0` is the housing query, −1/−1 is nothing.
    pub(crate) mouse_npc_index: i32,
    /// `Main.mouseNPCType` (`Main.cs:836`, default −1): the carried head's
    /// NPC type (0 = the housing query's "?"). `SetMouseNPC`
    /// (`Main.cs:3388-3392`) writes the pair.
    pub(crate) mouse_npc_type: i32,
    pub(crate) ui_left_press: bool,
    pub(crate) ui_right_press: bool,
    /// The frame's left-press edge snapshotted BEFORE the click cluster
    /// consumes `ui_left_press` (`handle_inventory_clicks` clears it every
    /// frame). The fullscreen map's pylon marker click reads it in the draw
    /// (`TeleportPylonsMapLayer.cs:83`/`:90` — `Main.mouseLeft &&
    /// Main.mouseLeftRelease`), which runs after the cluster.
    pub(crate) map_left_press: bool,
    /// `Main.unityMouseOver` (`Main.cs:298`): the fullscreen map's unity-potion
    /// team-hover latch (A07-0036 / `Main.cs:57491-57506`). Armed while the
    /// cursor rests on an eligible same-team head (`:57494-57498`), cleared
    /// when no eligible head hovers (`:57539-57542`) or outside the fullscreen
    /// map (`:63888`).
    pub(crate) unity_mouse_over: bool,
    /// `Main.mouseLeftRelease` as the capture interface reads it
    /// (`CaptureInterface.cs:984`). The C# sets it to `!Main.mouseLeft` at the
    /// draw tail (`Main.cs:51905-51912`, `:62172-62179`), so it holds LAST
    /// frame's raw-button-up; the frame head snapshots `!mouse_prev_down`
    /// here and then shifts `mouse_down` into it. `mine_prev_down` folds
    /// `controlUseItem` and `mine_released` models `Player.releaseUseItem`
    /// (forced true on held auto-reuse frames), so neither is the raw button.
    pub(crate) capture_left_release: bool,
    /// `Main.mouseRightRelease` (`Main.cs:67166`'s analog — the right
    /// button's release edge, consumed per frame).
    pub(crate) ui_right_release: bool,
    /// `Player.controlThrow` (`Main.cThrowItem`, default `T` —
    /// `Main.cs:67168`; the task's "Q key" is the rebind row, the vanilla
    /// seed is T): the held throw key, refreshed once per frame from the
    /// bind table (`world_sim/player.rs`'s input assembly).
    pub(crate) control_throw: bool,
    /// The right-button press edge captured BEFORE the player pass —
    /// `Main.mouseRight && !mouseInterface && Main.mouseRightRelease`'s
    /// `dropItemCheck` arm (`Player.cs:5147`). `update_editing` refreshes
    /// `place_prev_down` AFTER the player pass, so the drop gate reads this
    /// pre-pass snapshot instead (the C# evaluates the gate inside
    /// `Player.Update`, before the item-check pass).
    pub(crate) drop_right_edge: bool,
    /// The raw right-button press edge captured BEFORE the player pass
    /// without the `!mouseInterface` (`over_ui_hud_slot`) filter: the Wire
    /// Kite aiStyle-125 and golf-helper right-click kill gates read
    /// `Main.mouseRight && Main.mouseRightRelease` with no UI term
    /// (`Projectile.cs:36304`/`:53411`).
    pub(crate) raw_right_press: bool,
    /// `Player.noThrow` (`Player.cs:1456`): the NPC-hover throw lockout
    /// (`Main.cs:43030`/`:43067` arm it to 4; the port arms 2 from the void
    /// lens / tile-hover sites (`void_lens.rs`, `world_sim/editing.rs`,
    /// `signs.rs`) and 4 from the NPC-hover sites); `dropItemCheck` zeroes it
    /// on a closed inventory and counts it down (`Player.cs:5109-5116`).
    pub(crate) no_throw: i32,
    /// `Player.BlockInteractionWithProjectiles` (`Player.cs:3024`, W4-d21
    /// fold 2) — the static interaction cooldown: the static ctor arms 3
    /// (`:57125`), the gamepad inventory-close re-arms 3 (`:5050`), and
    /// `Main.DoUpdate` decrements it while the right button is released
    /// (`Main.cs:16849-16852`). The pet/money-trough/void-lens right-click
    /// arms gate on `== 0` (`:37964`). The port is keyboard+mouse (no
    /// gamepad re-arm); the decrement rides the editing pass head.
    pub(crate) block_interaction_with_projectiles: i32,
    /// W4-g56 — `Player.lastMouseInterface` (`Player.cs:1454`, latched at
    /// `Main.cs:61811-61812`: last frame's `mouseInterface`): the
    /// void-lens interaction gate reads it (`Main.cs:37688`). The port
    /// recomputes it at the interface-draw tail from the same hover
    /// surfaces that set `mouseInterface` (the slot/panel hit tests).
    pub(crate) last_mouse_interface: bool,
    /// The chat snippet hover's `Main.LocalPlayer.mouseInterface`
    /// (`RemadeChatMonitor.cs:98-107`), cached once per update so the many
    /// world-input `mouse_interface_now` reads stay cheap. Only LOG-row
    /// snippets claim it; the input-line snippet does not (A08-0180).
    pub(crate) chat_mouse_interface: bool,
    /// A08-0184 — `Main.cs:56893`/`:57560` leaves `player.mouseInterface = true`
    /// on the frame the fullscreen map closes (the `DrawMap` close button or a
    /// pylon `Teleport`), which blocks `controlUseItem` for the next update
    /// (`TriggersSet.cs:839-842`, cleared only by the next `DoDraw` head,
    /// `Main.cs:63516`). The port closes the map in the update phase, so the
    /// claim is raised here and cleared at the next `update_world_frame` head.
    pub(crate) fullmap_close_mouse_claim: bool,
    /// W4-g56 — the per-slot `TryInteractingWithVoidLens` answers
    /// (`Main.cs:27924`), computed once per draw at the draw head
    /// (`void_lens::update_selection`) and read by the projectile draw
    /// loop's type-734 arm. Indexed by projectile slot; 0 for non-lenses.
    pub(crate) void_lens_selection: Vec<u8>,
    /// W4-g56 — the inventory/chest slot glow (`ItemSlot.cs`'s four glow
    /// arrays, `ui/glow.rs`): the open-time clear (`SetGlowForChest`), the
    /// Sort-feedback writer (`ItemSorting.Sort:1586`), the per-frame decay
    /// (`UpdateInterface:522-544`) and the draw tint (`ItemSlot.Draw:2305-
    /// 2326`). The chest pair rides the open container (contexts 3/4/32).
    pub(crate) slot_glow: crate::ui::glow::GlowState,
    /// `Item.newAndShiny` (`Item.cs:316`) for the player inventory slots
    /// (`inv::INV_SLOTS` = 58: grid 0..50, coins 50..54, ammo 54..58, matching
    /// the C# `Player.inventory`, `Player.cs:5052-5058`; K1-6).
    pub(crate) new_and_shiny: [bool; crate::inv::INV_SLOTS],
    /// `Main.mouseRightRelease` as the vanilla recomputes it at the END of
    /// every draw (`Main.cs:53299-53306` menu, `:64169-64176` interface:
    /// `mouseRight ? false : true`) — the buff bar's cancel reads
    /// `mouseRight && mouseRightRelease` (`:44478`), which is the
    /// press-after-release frame. The C# static starts FALSE (`Main.cs:1790`,
    /// no initialiser); `App::new` and `app/flow.rs` seed it false to match,
    /// and `buff_cancel_gate` re-arms it (`!place_down`) on each interface
    /// draw, so only a real released tick arms the press edge.
    pub(crate) ui_right_release_latch: bool,
    /// `Main.mouseLeftRelease`'s in-world arm — the left button's release
    /// edge the achievement popup's click reads (`InGamePopups.cs:124`'s
    /// `Main.mouseLeft && Main.mouseLeftRelease`), consumed per frame.
    pub(crate) ui_left_release: bool,
    /// `Main.buffAlpha[Player.maxBuffs]` (`Main.cs:1008`): the buff bar's
    /// per-slot icon alpha (`Main.DrawBuffIcon`).
    pub(crate) buff_alpha: [f32; crate::buffs::MAX_BUFFS],
    /// The buff bar's right-click removal requests — the C# removes in the
    /// draw pass (`Main.cs:43348`); the port drains them in the tick.
    pub(crate) buff_removals: Vec<usize>,
    /// `Main.focusRecipe` (`Main.cs:1729`): the selected recipe's position
    /// in the RAW `Main.availableRecipe` list (`HandleCraftSlot`
    /// `NewCraftingUI.cs:510`, `UpdateContents` `:610`/`:622`) — the first
    /// click focuses, the next crafts. NOT a recipe-table index and NOT a
    /// shown-grid position (the W4-f23 index-space fix).
    pub(crate) focus_recipe: i32,
    /// `NewCraftingUI._selectedRecipeIndex` (`NewCraftingUI.cs:511`) — the
    /// SELECTED recipe-table index. `focus_recipe` is only its raw
    /// `availableRecipe` position (`:626-629`); keeping the table index means
    /// a list shift cannot retarget the craft slot (a13-click-02-3).
    pub(crate) selected_recipe: Option<usize>,
    /// The previous frame's RAW available list — `Main.availableRecipe`'s
    /// state across `Recipe.UpdateRecipeList`'s clear+rebuild: the refocus
    /// tail (`Recipe.cs:232-233`) captures `availableRecipe[focusRecipe]`
    /// from THIS list before the rebuild (`TryRefocusingRecipe` `:477-495`,
    /// wired in `frame/draw.rs`). Empty until the panel first draws.
    pub(crate) craft_last_available: Vec<usize>,
    /// `NewCraftingUI._recipes` + `_filteredRecipes` (`NewCraftingUI.cs:589-617`):
    /// persistent per-open grid entries (first-seen order, `available_index`
    /// updated each `UpdateContents`, `-1` when unavailable) and the shown
    /// recipe indices (`FitsFilter` at creation). Cleared only on `ResetRecipes`.
    pub(crate) craft_grid_entries: Vec<crate::ui::crafting_grid::RecipeEntry>,
    pub(crate) craft_grid_shown: Vec<usize>,
    /// `NewCraftingUI._resetForGuideItem` (`NewCraftingUI.cs:196`/`:577`):
    /// the `Main.guideItem` snapshot the recipe cache was built for (`None` =
    /// outside the Guide's crafting menu, the C#'s `null`). `UpdateContents`
    /// (`:592-595`) runs `ResetRecipes()` on `Main.InGuideCraftMenu &&
    /// Main.guideItem != _resetForGuideItem` (A08-0005). The port's `ItemSlot`
    /// is a value, so the identity test is by value.
    pub(crate) craft_reset_for_guide_item: Option<ItemSlot>,
    /// The craft grid's `UIScrollbar.ViewPosition` (`UIScrollbar.cs:37-47`):
    /// the wheel (`UIList.ScrollWheel` `:107-114`) and the bar's press/drag
    /// (`:126-143`, `:109-112`) write it; `SetView` clamps it to
    /// `contentHeight - listHeight` every rebuild.
    pub(crate) craft_scroll: f32,
    /// The bar's `_isDragging` grab offset (`UIScrollbar.cs:134-135`) —
    /// `Some` while the handle is held, `None` after `LeftMouseUp` (`:148`).
    pub(crate) craft_scroll_drag: Option<f32>,
    /// `_isHoveringOverHandle` (`UIScrollbar.cs:115-120`): re-derived every
    /// draw frame; the enter edge plays sound 12 (`:119`).
    pub(crate) craft_scroll_hover: bool,
    /// `Main.nearbyCraftingMouseOver` (`Main.cs:1309`): the nearby-chests
    /// toggle's hover latch (`CraftingUI.cs:354`'s
    /// `DoStatefulTickSound`), re-derived every draw frame the panel draws;
    /// the enter edge plays sound 12 (`Main.cs:3244`). Cleared by
    /// `Main.ResetInventoryState` (`:3225`) on the inventory open/close.
    pub(crate) nearby_crafting_mouse_over: bool,
    /// `Main._currentRecipeBeingCrafted` (`Main.cs:2352`): the held-repeat's
    /// recipe lock — a different recipe or a maxStack-1 product resets it.
    pub(crate) current_recipe_being_crafted: i32,
    /// `Main._preventCraftingBecauseClickWasUsedToChangeFocusedRecipe`
    /// (`Main.cs:2353`): the focus click's lock, cleared when the buttons
    /// release (`:42301-42305`).
    pub(crate) prevent_craft_click: bool,
    /// `UserInterface`'s pointer machine (`UserInterface.cs:53-91`, `:230-255`):
    /// the press/release → click/`DoubleClick` caches with the 500 ms window and
    /// the 200 ms state-change lockout. Fed by `app/loop.rs` (the front screens'
    /// event path) and ticked from `app/frame.rs`; the clock is `pointer_ms`,
    /// deterministic under `TR_SHOT`.
    pub(crate) pointer: ui::pointer::PointerState,
    /// The machine's clock in ms — `Main.TotalGameTime.TotalMilliseconds`'s
    /// analogue, derived from `anim_time` (1/60-pinned under `TR_SHOT`).
    pub(crate) pointer_ms: f64,
    /// The last `PointerEvent` the machine produced on the front screens' event
    /// path, read by `handle_front_click` and cleared there — the C#'s event
    /// delegate delivery (`UserInterface.cs:55-70`) without a listener table.
    pub(crate) pointer_event: Option<ui::pointer::PointerEvent>,
    pub(crate) mouse_pos: Vec2,
    /// `WiresUI.Settings.ToolMode` (`WiresUI.cs:23`, the static ctor
    /// seeds Red `:94`): the multicolor wrench's channel bitfield
    /// (`MultiToolMode`, `:13-21`). The radial's petal clicks XOR it
    /// (`ui/wires_ui.rs`), the smart-cursor lookup reads it
    /// (`Lookup::tool_mode`) and the kite ghost's tint mixes from it
    /// (`render/wire_kite.rs`). S1-W4-g81 residuals.
    pub(crate) wire_tool_mode: u8,
    /// `WiresUI.radial` (`WiresUI.cs:694-707`): the tool-mode radial's
    /// flower/badge state machine (`ui/wires_ui.rs`).
    pub(crate) wires_radial: ui::wires_ui::WiresRadial,
    /// `Main.cursorAlpha`/`cursorColorDirection`/`cursorScale`: the vanilla cursor
    /// pulse, advanced once per frame by `Main.CursorColor` (`Main.cs:52477`).
    pub(crate) cursor: ui::cursor::CursorState,
    // (Batch-H keep-one: the g81 App-level `cursor_item_icon_enabled`
    // mirror dropped — the C# field is `Player.cursorItemIconEnabled`
    // (`Player.cs:1850`), the ONE truth g79's paint gates, the wiring/
    // mining in-reach latch and the icon pass all read.)
    /// `Player.cursorItemIconEnabled` (`Player.cs:1856`): the held-tool
    /// cursor-icon latch — the wiring/mining tools arm it in reach
    /// (`Player.cs:46756-46760`/`:45620-45624`), `MouseOversClear` clears
    /// it per accepted non-capturing update (`Main.cs:47742-47752`, called
    /// at `:17310`). S1-W4-g81.
    pub(crate) cursor_item_icon_enabled: bool,
    /// `Player.cursorItemIconID` (`Player.cs:1854`): the tile-interaction
    /// hover-icon override — `TileInteractionsMouseOver`'s arms decode the
    /// hovered tile into an item id (the altar 6135/6136/1293,
    /// `Player.cs:34524-34536`/`:34309-34314`), the `ItemCheck` head's
    /// bait/solution arms write the carried kind (`:42615-42650`). Non-zero
    /// REPLACES the held kind in `DrawInterface_40_InteractItemIcon`
    /// (`Main.cs:45057-45060`). i32, NOT u16 — the sign arm's in-box clear
    /// writes the `-1` sentinel (`Player.cs:34306`). W4-g86 research/244
    /// phase 1.
    pub(crate) cursor_item_icon_id: i32,
    /// `Player.cursorItemIconText` (`Player.cs:1858`, default `""`): the
    /// container/dresser hover NAME — layer 40 draws it through
    /// `MouseText(Text, 0, 0)` (`Main.cs:45102-45105`). W4-g86 research/244
    /// phase 1.
    pub(crate) cursor_item_icon_text: String,
    /// `Player.cursorItemIconPush` (`Player.cs:1856`): the icon's extra
    /// offset — layer 40 draws at `mouse + (10 + Push, 10 + Push)`
    /// (`Main.cs:45089`); the pole's bait arm pushes 6, the solution arm 10
    /// (`Player.cs:42622`/`:42633`). W4-g86 research/244 phase 1.
    pub(crate) cursor_item_icon_push: i32,
    /// `Player.cursorItemIconReversed` (`Player.cs:1852`): layer 40's
    /// `SpriteEffects.FlipHorizontally` (`Main.cs:45083-45086`). Cleared
    /// ONCE per frame at the `DoUpdate` head (`Main.cs:17117`), NOT inside
    /// `MouseOversClear` (definition `:47742-47752`, called at `:17310` —
    /// the quad clears on every accepted non-capturing update, the reversed
    /// flag at the head). W4-g86 research/244 phase 1.
    pub(crate) cursor_item_icon_reversed: bool,
    /// `Main._itemIconCacheScreenPosition`/`_itemIconCacheSelectedItemID`/
    /// `_itemIconCacheTime` (`Main.cs:2597-2601`): the 10-frame icon
    /// linger after the tool leaves reach (`ItemIconCacheUpdate`
    /// `:47754-47759`, `ItemIconCacheVerification` `:47761-47779`).
    pub(crate) item_icon_cache_pos: Vec2,
    pub(crate) item_icon_cache_kind: u16,
    pub(crate) item_icon_cache_time: i32,
    /// Last value passed to `Window::set_cursor_visible`, so the OS pointer is only
    /// toggled when the in-world HUD (and thus the vanilla cursor) appears.
    pub(crate) os_cursor_hidden: Option<bool>,
    pub(crate) mine_down: bool,
    pub(crate) place_down: bool,
    pub(crate) mine_target: Option<(i32, i32)>,
    pub(crate) mine_timer: f32,
    /// The current dig's break interval in seconds (the pre-i29 mining
    /// pacing; the crack overlay now reads the `hit_tile` book directly —
    /// W4-g77 — while `sync_mine_crack_state` keeps this pair fresh for
    /// the mining-state witnesses).
    pub(crate) mine_hardness: f32,
    /// S1-P-i33 — the wall-hammer hit counter (`Player.PickWall`'s `hitTile`
    /// damage book, `Player.cs:45944-45945`): the number of `useTime / 2`-tick
    /// hits landed on the current wall target. The break fires at
    /// `ceil(100 / (hammer * 1.5))` hits — an integer count, so the cadence
    /// is exact (the crack overlay reads the `hit_tile` book — W4-g77).
    pub(crate) mine_wall_hits: i32,
    /// The render-side per-slot crack styles for the `hit_tile` book
    /// (`HitTile.cs:23`'s `crackStyle` + `:82`'s static `lastCrack`): the
    /// sim book is RNG-free (i29), so `CrackStyles` rolls on the slot's
    /// new occupancy (the C# rolls on `HitTileObject.Clear`, i.e. slot
    /// reuse — `HitTile.cs:29-46`). W4-g77 replaced the single-style
    /// projection with the book-driven walk.
    pub(crate) mine_crack_styles: crate::render::tile_cracks::CrackStyles,
    /// `HitTile.rand` (`HitTile.cs:78`): the crack-style stream. Deviation:
    /// the C# seeds it `DateTime.Now.Ticks`; the port seeds the world seed
    /// (determinism rule, ANALYSIS "The tile-crack overlay").
    pub(crate) mine_crack_rng: tr_core::UnifiedRandom,
    /// `TileDrawing._rand` (`TileDrawing.cs:104`, seeded `:191`): the
    /// renderer-lifetime `_rand` stand-in. The per-frame drip emission
    /// (`foliage::emit_liquid_drops_area`) rolls its `Next(num*2)` gates here
    /// and the foliage leaf/light gates (`foliage::draw_tree_foliage` via
    /// `draw_tiles`) step the same stream — PERSISTENT across frames, the
    /// unified C# `_rand` shape (c20045-c20057). The C# parameterless ctor is
    /// clock-seeded (`UnifiedRandom.cs:18-21`); the port seeds the world seed
    /// (the `mine_crack_rng` deviation class).
    pub(crate) tile_draw_rand: tr_core::UnifiedRandom,
    /// W4-f6 wiring — `LiquidRenderer._random` (`LiquidRenderer.cs:132`):
    /// the lava-bubble PRIVATE stream (`InternalPrepareDraw` :558/:562).
    /// Same clock-seed → world-seed deviation; NOT a `SwapRandom` key.
    pub(crate) liquid_rand: tr_core::UnifiedRandom,
    pub(crate) edit_target: Option<(i32, i32)>,
    /// The smart cursor's continuity locks (`SmartCursorHelper`'s two
    /// static `Point?` fields — the M7-SMARTCURSOR-1 app wiring).
    pub(crate) smart_cursor: tr_core::smart_cursor::ContinuityState,
    /// `Main.SmartCursorWanted_Mouse` (`Main.cs:2011`, the mouse's
    /// `SmartCursorIsUsed`, `:2889`): the **runtime** smart-cursor state,
    /// flipped on the left-Shift press edge
    /// (`Player.TryToToggleSmartCursor`, `Player.cs:24867`/`:28814-28820`) and
    /// gating the lookup (`world_sim/smart_cursor::enabled`). Vanilla starts
    /// it off (`Main.cs:67179`), so the port's default is `false`; the
    /// persisted `settings.smart_cursor_toggle` is the toggle-mode flag
    /// (`Main.cSmartCursorModeIsToggleAndNotHold`, `Main.cs:67178`), **not**
    /// this state.
    pub(crate) smart_cursor_used: bool,
    /// W4-g86: `Main.SmartInteractTileCoords`/`…Selected` + the interaction
    /// rect (`Main.cs:2035-2045`) — the smart-interact lookup's output
    /// (`world_sim/smart_interact.rs`, `Player.SmartInteractLookup`
    /// `Player.cs:17374`), the feed of the tile-outline overlay.
    pub(crate) smart_interact: crate::world_sim::smart_interact::SmartInteractState,
    pub(crate) world_path: PathBuf,
    pub(crate) dev_break: Option<(i32, i32)>,
    pub(crate) dev_place: Vec<(i32, i32, u16)>,
    pub(crate) camera: Vec2,
    /// The gfx-quality state (S1-B-6): `Main.gfxQuality`'s adaptive loop and
    /// the per-update budgets it feeds (`Main.cs:953`/`:955`,
    /// `:16960-17101`).
    pub(crate) gfx_quality: world_sim::gfx_quality::GfxQuality,
    /// The world-event schedulers' state (S1-F-14): `LanternNight`,
    /// `BirthdayParty` and `CultistRitual`'s delay machine.
    pub(crate) world_events: crate::world_events::WorldEvents,
    /// `DebugOptions`'s three shared statics (the `94 DevCommands` sync
    /// state, `Testing/DebugOptions.cs:10-14`; W4-g50 re-probe).
    pub(crate) debug_shared: crate::debug_options::DebugOptionsShared,
    /// `Main.stopTimeOuts` (`Main.cs:576`, default false): toggled by the
    /// `/notimeouts-server` / `/notimeouts-client` debug commands
    /// (`ToolkitDebugCommands.cs:796-810`, A08-0041). The port's timeout
    /// logic is unported, so the flag stores for parity.
    pub(crate) stop_timeouts: bool,
    /// W4-c39: the event skies (`LanternSky`/`PartySky`,
    /// `GameContent/Skies/`) — the lantern-night lanterns and the party
    /// balloons, activated/deactivated by the schedulers' UpdateTime edges.
    pub(crate) event_skies: crate::event_skies::EventSkies,
    /// The event skies' 60 Hz accumulator (the `SkyManager.Update` cadence).
    pub(crate) event_skies_accumulator: f32,
    /// The C#'s draw-time camera state (`Main.cs:463`/`:477`/`:1097-1099`):
    /// the teleport lerp pair, the object-tracking pan and the vestigial
    /// `DebugCameraPan` accumulator. S1-B-4 moved the camera update to the
    /// draw path; the update tail runs the pan/lerp walks (`:17814-17815`).
    pub(crate) camera_state: world_sim::camera::CameraState,
    /// `Main.instance.CameraModifiers` (`Main.cs:64356`): the punch /
    /// fixed-move screen-shake stack (`Graphics/CameraModifiers/CameraModifierStack.cs`),
    /// applied by `update_camera_at_draw` before the `(int)` truncation.
    pub(crate) camera_modifiers: world_sim::camera::CameraModifierStack,
    pub(crate) zoom: f32,
    /// c23806: the previous draw's `Main.GameZoomTarget` (the
    /// `GameViewMatrix.Zoom` product `Main.cs:63704` wrote in the last
    /// `DoDraw`). The update half's pan (`PlayerInput.cs:2570`) and the
    /// draw-time clamp read that value, not this tick's just-changed `zoom`.
    pub(crate) last_draw_zoom: f32,
    /// `TR_ZOOM` pins the zoom for screenshots, ignoring the settings value.
    pub(crate) zoom_pinned: bool,
    pub(crate) debug: bool,
    /// The debug *window* (the typed always-present overlay, top-left). Its own
    /// toggle (F4) so it can be up while the large `TR_DEBUG` overlay is off.
    pub(crate) debug_overlay: bool,
    /// `Main.hideUI` (`Main.cs:2267`): the F11 interface-hide toggle
    /// (`DoUpdate_F11_ToggleUI`, `Main.cs:18682-18704`). While true the
    /// `DrawInterface_8_CheckF11UIHideToggle` layer (`:46175-46183`) returns
    /// false, so every later interface layer stands down (W4-g21 batch 2).
    pub(crate) hide_ui: bool,
    /// `Main.drawDiag` (`Main.cs:590`): the F7 graphics-diagnostics cycle
    /// (`DoUpdate_F7_ToggleGraphicsDiagnostics`, `Main.cs:18706-18732`) —
    /// `(drawDiag + 1) % 3`; >0 forces `showFrameRate` (`:62479-62481`) and
    /// clears the net-diagnostics flag (`:18440-18443`).
    pub(crate) draw_diag: i32,
    /// `Main.shouldDrawNetDiagnosticsUI` (`Main.cs:728`): the F8 net-diagnostics
    /// toggle (`DoUpdate_F8_ToggleNetDiagnostics`, `Main.cs:18734-18753`);
    /// turning it on zeroes `drawDiag` (`:18462-18465`).
    pub(crate) net_diag: bool,
    /// `Main.showFrameRate` (`Main.cs:1074`): the F10 FPS toggle
    /// (`DoUpdate_F10_ToggleFPS`, `Main.cs:18772-18793`) — `DrawFPS`
    /// (`Main.cs:21910-21935`) draws the fps/ups line while it holds.
    pub(crate) show_frame_rate: bool,
    /// `Main.releaseUI` (`Main.cs:2269`): the F11 press-edge latch.
    pub(crate) release_ui: bool,
    /// `Main.drawRelease` (`Main.cs:592`): the F7 press-edge latch.
    pub(crate) draw_release: bool,
    /// `Main.netRelease` (`Main.cs:1070`): the F8 press-edge latch.
    pub(crate) net_release: bool,
    /// `Main.frameRelease` (`Main.cs:1072`): the F10 press-edge latch.
    pub(crate) frame_release: bool,
    /// `Main.backSpaceRate`/`Main.backSpaceCount` (`Main.cs:1949-1951`): the
    /// shared held-Backspace repeat machine `Main.GetInputText` steps every
    /// frame (`:20369-20387`) for the focused search bar / legacy menu text
    /// field, plus its previous-frame held bit (c2099/c2100).
    pub(crate) text_backspace_repeat: crate::ui::keyboard::BackspaceRepeat,
    pub(crate) text_backspace_old: bool,
    /// `Main.RGBRelease` (`Main.cs:1066`): the Shift+F9 lighting-chord
    /// latch (`DoUpdate_F9_ToggleLighting`, `Main.cs:18755-18770`) — cleared
    /// while the chord is held, re-armed when it is not. The C# starts it
    /// false but its per-frame else-arm arms it before any key arrives; the
    /// event-driven port starts armed (like `alt_enter_latch`).
    pub(crate) rgb_release: bool,
    /// `Main.toggleFullscreen` (`Main.cs:1961`): the Alt+Enter press-edge
    /// latch (`DoUpdate_AltEnter_ToggleFullscreen`, `Main.cs:18665-18680`).
    /// The C# starts it false but its per-frame else-arm arms it before any
    /// key arrives; the event-driven port starts armed.
    pub(crate) alt_enter_latch: bool,
    /// `Player.releaseInventory` (`Player.cs:1843`): the `controlInv`
    /// press-edge latch (`Player.cs:25253-25264`). `TryOpeningFullscreenMap`
    /// (`:29360`) and `ToggleInv`'s map arm (`:4970`) clear it, so a key bound
    /// to BOTH map-full and inventory never runs both arms on one press.
    pub(crate) release_inventory: bool,
    /// `Main.allChestStackHover` (`Main.cs:1297`): the quick-stack button's
    /// hover latch (`DoStatefulTickSound`, `Main.cs:41865`, W4-g21 batch 3).
    pub(crate) all_chest_stack_hover: bool,
    /// `Main.inventorySortMouseOver` (`Main.cs:1299`): the sort button's hover
    /// latch (`DoStatefulTickSound`, `Main.cs:41890`, W4-g21 batch 3).
    pub(crate) inventory_sort_hover: bool,
    /// `Main.hotbarLockMouseOver` (`Main.cs:42515`): the hotbar-lock icon's
    /// hover latch (`DoStatefulTickSound`, W4-g21 batch 5 host 71).
    pub(crate) hotbar_lock_hover: bool,
    /// `Main.toggleAccMouseOver` (`Main.cs:47588`): the builder-accessory
    /// toggle row's shared hover latch — the block-replacement and
    /// torch-biome-swap icons feed it (`DoStatefulTickSound(ref int, state)`,
    /// `Main.cs:3249-3259`; -1 = none hovered). W4-g21 batch 5 hosts 72/73.
    pub(crate) toggle_acc_hover: i32,
    /// The world housing banners' hover boxes (`DrawNPCHousesInWorld`,
    /// `Main.cs:40711-40832`), rebuilt each draw while `EquipPage == 1` — the
    /// right-click kick-out hit-tests them (`Main.cs:40824-40829`, W4-g21
    /// batch 4 host 53).
    pub(crate) house_banners: Vec<crate::house_banners::Banner>,
    /// `UIWorldGenDebug.IsActive` (`UIWorldGenDebug.cs:794`) — the F5 debug
    /// pass-list overlay over the loading screen (`UIWorldLoad.cs:50-53`'s
    /// `DebugOptions.enableDebugCommands && F5` arm, the port's `TR_DEBUG`
    /// stand-in). W4-f23 closeout item 1: the driver lands as an overlay,
    /// not a new FrontScreen variant (the d85 dev-screens co-lane owns the
    /// full screen; this wires the parked element halves to the live job).
    pub(crate) worldgen_debug_open: bool,
    /// `UIWorldGenDebug.searchText` (`UIWorldGenDebug.cs:739`, written by
    /// `searchBar.OnSearchContentsChanged`, `:1037-1040`) — the live pass-list
    /// search query: the search bar's contents and the `UpdateFilter`
    /// (`:1379-1410`) filter over `MatchesSearch` (`:1370-1377`). A fresh
    /// `UIWorldGenDebug` starts with an empty query (`Open`/`Close`, `:847-
    /// 872`), so the overlay toggles clear it.
    pub(crate) worldgen_debug_search: String,
    /// The F5 overlay's interactive state — `Config.HighlightedPassNames`
    /// (`dev-worldgen.json`, `UIWorldGenDebug.cs:59-85`), the range-click
    /// anchor (`:771`) and the right-click suppress latch (`:235`). Loaded on
    /// open (`OnActivate` → `Config.Load` `:1184`), cleared on close (A08-0020).
    pub(crate) worldgen_debug_ui: ui::worldgen_debug::OverlayState,
    pub(crate) keys: HashSet<KeyCode>,
    /// The raw physical key-down set (`Main.keyState`): unlike [`Self::keys`]
    /// it is NOT pruned by the chat's `WritingText` arm, so Alt+Enter still
    /// works with the chat open (`DoUpdate_AltEnter_ToggleFullscreen` reads
    /// the raw state, `Main.cs:18665-18680`).
    pub(crate) physical_keys: HashSet<KeyCode>,
    /// `Main.cUp`..`Main.cMount` (`Main.cs:2161-2189`): the live gameplay
    /// bind table, mirrored from `settings.keybinds` so a rebind in the
    /// settings screen changes the input pass without a relaunch
    /// ([`App::apply_settings`]).
    pub(crate) keybinds: [String; crate::input_map::BIND_COUNT],
    /// `Main.cMapStyle`..`Main.cMapZoomIn` (`Main.cs:2233-2243`).
    pub(crate) map_binds: [String; crate::input_map::MAP_BIND_COUNT],
    /// The `controlMount` press edge's previous state (`Player.releaseMount`,
    /// `Player.cs:25064-25075`: fire `QuickMount()` while the latch stands,
    /// clear it on the held tick, re-arm it on the release tick). The C#
    /// latch defaults false (not ready); this Rust field is its inverse (the
    /// key's last-tick state, true = not ready, read as `key && !mount_prev`
    /// in `world_sim/player.rs`). `App::new` and `app/flow.rs` seed it TRUE
    /// (not ready), so a key already held on the first tick does not fire
    /// until an unheld tick has armed it, like a fresh C# `Player`. An `App`
    /// field rather than a `static` so two headless apps in one test process
    /// cannot share it.
    pub(crate) mount_prev: bool,
    /// `Player.releaseQuickHeal` (`Player.cs:1754`): the quick-heal press
    /// edge (`:25000-25011`), the per-player twin of `mount_prev` (same
    /// inverted latch: C# defaults false = not ready; Rust true = not ready,
    /// seeded true in `App::new`/`app/flow.rs`, read as `key && !quick_heal_prev`
    /// in `world_sim/player.rs`).
    pub(crate) quick_heal_prev: bool,
    /// `Main.gamePaused` (`Main.cs:1052`): the world-sim freeze written by the
    /// two pause sources — the focus arm (`Main.cs:17410`) and the in-game
    /// gate's arm pair (`Main.cs:17472-17476`). The constructor starts it
    /// `false`, and the shared world-install tail [`App::enter_loaded_world`]
    /// (plus the fresh [`App::new`] a `swap_world` builds) carries the same
    /// clean reset — an explicit port invariant mirroring the C#'s first
    /// in-world frame (`gamePaused = false` at `Main.cs:17476` / `:20136`;
    /// `WorldFile.LoadWorld` itself has no `gamePaused` write). Read by the
    /// Phase-2 HUD overlay.
    pub(crate) game_paused: bool,
    /// `FocusHelper.IsSelectedApplication`'s core (`FocusHelper.cs:135-136` —
    /// `Main.instance.IsActive`): the window's focus, fed by winit's
    /// `WindowEvent::Focused` (`app/loop.rs`). Defaults to `true` so a headless
    /// frame (no window events) plays like a focused one.
    pub(crate) window_focused: bool,
    /// `Main.imeCompositionActive` (`Main.cs:20369`, `:20388`, assigned from
    /// `Platform.Get<IImeService>().CompositionString` at `:20393`): fed by
    /// winit's `WindowEvent::Ime` (a non-empty `Ime::Preedit` holds it, an
    /// empty preedit / `Ime::Commit` / disable clears it) and read by
    /// `get_input_text` ([`crate::ui::keyboard::InputKeys::ime_composition`]).
    pub(crate) ime_composition: bool,
    /// `Main.imePanelAnchor` (`Main.cs:41917-41924`, `SetIMEPanelAnchor`):
    /// the sign editor's `NPCChatPanel.cs:253` `vector2 + (0, 54)` target
    /// (xAnchor 0), recorded by `ui::npc_chat::draw_panel` each draw and
    /// pushed to the window through `set_ime_cursor_area` in `app/loop.rs`
    /// (`sync_chat_ime`) while the sign editor owns the IME. `None` when no
    /// composition is drawn.
    pub(crate) sign_ime_anchor: Option<(f32, f32)>,
    /// `PlayerInput.MouseInfo.XButton1`'s held state (`WorldUpdateStepper.cs:48`
    /// — the step key's mouse arm). Fed by winit's `MouseButton::Back`
    /// (`app/loop.rs`); consumed by the Phase-2 stepper.
    pub(crate) mouse_back_held: bool,
    /// `PlayerInput.MouseInfo.MiddleButton`'s held state (`MouseKeys`
    /// `"Mouse3"`, `PlayerInput.cs:1445-1449`). Fed by winit's
    /// `MouseButton::Middle` (`app/loop.rs`); read by `input_map::MouseHeld`.
    pub(crate) mouse_middle_held: bool,
    /// `PlayerInput.MouseInfo.XButton2`'s held state (`MouseKeys` `"Mouse5"`,
    /// `PlayerInput.cs:1455-1459`). Fed by winit's `MouseButton::Forward`
    /// (`app/loop.rs`); read by `input_map::MouseHeld`.
    pub(crate) mouse_forward_held: bool,
    /// `Main.GameUpdateCount` (`Main.cs:857`/`:2772`) — one increment per
    /// *executed* world step (`DoUpdateInWorld_Inner`'s head, `Main.cs:17746`),
    /// not per drawn frame (that is [`App::frame_count`]). Initialised 65536 by
    /// `ResetGameCounter` (`Main.cs:6725-6728`), whose `OnWorldLoad` hook
    /// (`Main.cs:6890`) makes a world load reset it — the fresh [`App::new`]
    /// a `swap_world` builds carries the same reset. The Phase-2 stepper's
    /// `StartUpdateCount` pin and the HUD overlay read it.
    pub(crate) game_update_count: u32,
    /// `Terraria.Testing.WorldUpdateStepper` (`WorldUpdateStepper.cs:7-58`)
    /// — the testing step-frame state; see [`crate::world_stepper`]. The
    /// `pauseworld` toggle, the End/NumpadAdd/XButton1 pacing and the
    /// `Updates Since Paused` overlay pin live here; the gate site is
    /// `app/frame.rs`'s `step_allowed` (`Main.cs:17278`).
    pub(crate) stepper: crate::world_stepper::WorldUpdateStepper,
    /// The step keys' this-frame reading
    /// (`WorldUpdateStepper.GetStepKeyState`'s `down`, `:39-43`): pinned at
    /// the frame head where the events have landed, consumed by the
    /// `Main.cs:17278` gate.
    pub(crate) step_input_down: bool,
    /// The step keys' previous-frame reading (the `wasDown` half, `:42`).
    /// Shifted from [`App::step_input_down`] every frame — the
    /// `Main.oldKeyState = Main.keyState` snapshot's analog
    /// (`Main.cs:18381-18382`, the region the port already runs at the frame
    /// head through [`App::update_view_zoom_keys`]).
    pub(crate) step_input_was: bool,
    pub(crate) mouse_down: bool,
    /// Last drawn frame's raw `Main.mouseLeft` (the physical left button):
    /// the C# draw tail leaves `Main.mouseLeftRelease = !Main.mouseLeft`
    /// (`Main.cs:51905-51912`), the frame-head snapshot the capture interface
    /// reads. `mine_down` folds `controlUseItem` and is not this raw button.
    pub(crate) mouse_prev_down: bool,
    /// `Main.mouseX`/`Main.mouseY` at the previous `UpdateMainMouse`
    /// (`PlayerInput.cs:915-921`: `lastMouseX = mouseX; mouseX =
    /// PlayerInput.MouseX`) — the per-frame snapshot the W4-d10
    /// counterweight channel delta reads (`Projectile.cs:67521`). Shifted
    /// at the frame head beside the `step_input` pair (the same
    /// `DoUpdate_HandleInput` region, `Main.cs:17158`).
    pub(crate) mouse_tick_prev: Vec2,
    /// `Main.mouseX - Main.lastMouseX` (and Y) in the world-update zoom
    /// basis - `SetZoom_MouseInWorld` (`PlayerInput.cs:2563-2577`) scales
    /// both screen offsets by `1 / RenderZoom`, so the delta is the raw
    /// screen delta divided by the zoom (the per-component `(int)`
    /// truncations differ from the scaled difference by at most 1 px).
    /// Refreshed at the frame head; the counterweight channel push drains
    /// it through `YoyoInputs::mouse_delta` at the projectile tick
    /// (`Projectile.cs:67521`, the W4-d10 un-park).
    pub(crate) mouse_tick_delta: Vec2,
    pub(crate) last_frame: Instant,
    pub(crate) frame_history: VecDeque<f32>,
    pub(crate) last_stats: tr_render::sprite::RenderStats,
    pub(crate) bench_frames: Option<u32>,
    pub(crate) bench_samples: Vec<f32>,
    pub(crate) frame_count: u64,
    /// c2058 — `PlayerInput.ScrollWheelDelta`'s per-frame wheel sum: the
    /// raw 120-unit detents accumulated since the frame tagged by `.0`
    /// (`frame_count`) plus the fractional residue inside that frame. The
    /// wheel arm converts it once with the C# truncating /120 division.
    pub(crate) wheel_accum: (u64, f32),
    pub(crate) shot_path: Option<PathBuf>,
    pub(crate) shot_at: u64,
    pub(crate) atlas_stats: (u32, u32, usize, usize),
    /// Reused light-map storage (D1) and dark-rect merge scratch (A3/A4).
    pub(crate) light: LightMap,
    pub(crate) scratch: DrawScratch,
    pub(crate) tile_stats: TileDrawStats,
    pub(crate) stats_on: bool,
    pub(crate) stats_acc: StatsAcc,
    pub(crate) debug_cache: DebugCache,
    pub(crate) light_mode: LightMode,
    /// S1-E-19: the legacy lighting engine (`LegacyLighting.cs`) — the
    /// White/Retro/Trippy modes' additive path. `None` while Color (the
    /// modern engine) is active; constructed on the first legacy frame and
    /// kept across mode switches (the C# `Lighting.LegacyEngine` is a static
    /// singleton, `Lighting.cs:23`).
    pub(crate) legacy_light: Option<tr_core::lighting::legacy::LegacyLighting>,
    /// `Main.mouseTextColor`: oscillates 190..=255 each frame, driving torch/lava/shimmer
    /// crystal-wall flicker (`DoUpdate_AnimateCursorColors` in Main.cs).
    pub(crate) mouse_text_color: u8,
    pub(crate) mouse_text_color_dir: i8,
    /// `Main.eclipseLight` (`Main.cs:1211`): the eclipse darkening rides the
    /// day clock and decays 0.01 per `SetBackColor` call (`:63845-63860`);
    /// the draw pass steps it (W4-g70 lane 8).
    pub(crate) eclipse_light: f32,
    /// `Main.SmoothedMushroomLightInfluence` (`Main.cs:1283`): the ±0.01/
    /// −0.02 walk toward `MushroomTileCount / 160` (`:61945-61970`), stepped
    /// once per draw before `SetBackColor`.
    pub(crate) mushroom_light_influence: f32,
    /// `Main.demonTorch` / `Main.demonTorchDir` (`DoUpdate_AnimateTileGlows`).
    pub(crate) demon_torch: f32,
    pub(crate) demon_torch_dir: f32,
    /// `Main.invAlpha` / `Main.invDir` (`Main.cs:1386-1388`): the Interface
    /// Logic 2 pulse (`DrawInterface_24_InterfaceLogic2`, `:45695-45711`) —
    /// the crafting grid's selection-overlay tint `Main.inventoryBack`
    /// (`ItemSlot.cs:2373`). W4-f23 deviation fix: was the midpoint-210
    /// constant.
    pub(crate) inv_pulse: crate::ui::inv_pulse::InvPulse,
    /// `Player.releaseMapStyle` (`Player.cs:1838`): the Tab map-style
    /// cycle's press latch (`:24951-24964`).
    pub(crate) release_map_style: bool,
    /// `Main.martianLight` / `Main.martianLightDir` (`Main.cs:1231-1233`,
    /// the same `DoUpdate_AnimateTileGlows`, `:18251-18261`): the 0.015
    /// bounce that feeds `TileDrawing._martianGlow` (`:498-499`). It ticks
    /// EVERY frame in C# — no event gate (`Main.cs:17145` is unconditional);
    /// the "0 outside the event" reading was wrong (W4-g12 doc-sweep).
    pub(crate) martian_light: f32,
    pub(crate) martian_light_dir: f32,
    /// `Main.DiscoR/G/B` and the `Main.DiscoStyle` cycle (`DoUpdate_AnimateDiscoRGB`).
    pub(crate) disco: [u8; 3],
    pub(crate) disco_style: u8,
    /// `Main.masterColor` / `Main.masterColorDir` (`Main.cs:1235-1237`,
    /// `DoUpdate_AnimateCursorColors` `:18225-18235`): the master-rarity
    /// name pulse the tooltip's −13 colour reads (W4-f28). Init 1f / 1
    /// (`Main.Initialize`, `:66833-66834`).
    pub(crate) master_color: f32,
    pub(crate) master_color_dir: i32,
    /// `TileLightScanner._random` seed; advanced once per frame like `NextSeed()`.
    pub(crate) light_rng_seed: u64,
    pub(crate) anim_time: f32,
    /// `Main.timeForVisualEffects` (`Main.cs:1280`, `:17437-17440`): the
    /// per-Update tick counter (wrapped at 216000), incremented by 1 on each
    /// accepted update after the capture gate (`Main.cs:17161-17165`) and the
    /// focus-pause return (`:17402-17413`), before the `gameMenu` return
    /// (`:17441`). Distinct from `anim_time`: frozen on focus pause and an
    /// exact tick count, not seconds.
    pub(crate) time_for_visuals: f64,
    /// Cellular liquid flow (`Liquid.UpdateLiquid`), ticked at 30 Hz via
    /// the engine's `skipCount` driver (`WorldGen.cs:72294-72302`) — the
    /// counter rides [`LiquidSystem`] itself, the C# static's home.
    pub(crate) liquids: LiquidSystem,
    pub(crate) liquid_step: FixedStepper,
    /// `LiquidRenderer._frameState`/`_waterfallFrameState`
    /// (`LiquidRenderer.cs:831-847`): the wind-driven liquid texture clock,
    /// advanced once per client update (`Main.cs:17043`) beside the wind
    /// sway counters. The two integer frames ride the G6 key's `anim` slot
    /// (packed) and feed `draw_waters`' source rows.
    pub(crate) liquid_clock: tr_core::liquid_draw::LiquidAnimClock,
    /// `CraftingUI._lastFilter` (`CraftingUI.cs:130`): the station filter the
    /// player's right-click on a crafting station installed
    /// (`Player.GetCraftingFilterForTile`, `Player.cs:33623-33643`, via
    /// `OpenCloseFilter`); `CraftingUI.RecipeFilterHack` exposes it to
    /// `Recipe.UpdateRecipeList` only while the crafting page is up
    /// (`CraftingUI.cs:112-121`) — the port reads it behind the same gate.
    pub(crate) craft_filter: Option<craft::CraftingFilter>,
    /// `NewCraftingUI._openedWithoutFilter` (`NewCraftingUI.cs:903`, read at
    /// `:949-953`): true when the current UI state was entered without a
    /// station filter, so the first same-filter station click installs the
    /// filter and the next one clears it (`SetFilter(null)` + sound 12)
    /// instead of closing the panel.
    pub(crate) craft_opened_without_filter: bool,
    /// `NewCraftingUI._filterer` (`NewCraftingUI.cs:216`, built at `:281-299`):
    /// the 11-tab recipe filter strip's state. `Main.focusRecipe` stays an
    /// `availableRecipe` index while the grid shows only the survivors
    /// (`:596-611`), which is what `craft::available_with_gates` + [`shown`]
    /// reproduce.
    pub(crate) craft_filters: crate::craft_filter::FilterBoard,
    /// `Main.waterfallManager`: scanning, animation counters and draw geometry.
    pub(crate) waterfall: tr_core::waterfall::WaterfallManager,
    pub(crate) waterfall_step: FixedStepper,
    /// `Main.tileFrame`/`tileFrameCounter` + `weatherVaneBobframe`
    /// (`Main.cs:1596-1597`, `:2237`) — the animated-tile animator
    /// (`Main.AnimateTiles`, `Main.cs:18516-19304`), ticked once per client
    /// update beside the waterfall animator (`Main.cs:17148-17150`),
    /// S1-G-1f. `draw_tiles` reads its rows/counters; the G6
    /// `WorldFrameKey::tile_anim` covers every value it feeds the draw.
    pub(crate) tile_anim: tr_core::drawdata_anim::TileAnimator,
    pub(crate) tile_anim_step: FixedStepper,
    /// `Animation._temporaryAnimations` (`Animation.cs:10-12`, `:102-196`):
    /// the live temporary tile-animation registry (349/441/468/593/594).
    /// Registrations: `world_sim/wiring.rs` (349/593/594), the 441/468 tile
    /// use (`world_sim/editing/doors.rs`) and the `77 TemporaryAnimation`
    /// handler (`app/netglue.rs`); ticked by `animate_tiles_phase`
    /// (`Main.cs:17328`); read by the tile/outline draws.
    pub(crate) temporary_animations: crate::drawdata_cases_b::TemporaryAnimations,
    /// `Main.critterCage` (`Main.cs:1445`): set by the tile draw when a cage
    /// cell is drawn (`TileDrawing.cs:5672` etc.), cleared at the non-solid
    /// pass head (`:474`). The port's single row-major pass raises it during
    /// `draw_tiles` and the animator consumes the previous frame's value.
    pub(crate) critter_cage: bool,
    /// W4-f14: `Main.critterCage` + the `Main.*CageFrame` tables
    /// (`Main.cs:1445`, `:66902-66972`) — the critter-cage animator
    /// (`Main.AnimateTiles_CritterCages`, `Main.cs:13511-16596`), ticked at
    /// the `AnimateTiles` tail (`Main.cs:19583`) on the SAME accumulator
    /// and `Main.rand` stream as `tile_anim`. PROCESS state in the C# —
    /// never re-zeroed per world (the `:8393-8394` reset covers
    /// `tileFrame` only); `new` replays the 3600-tick startup warm-up
    /// (`Main.cs:6800-6807`). `draw_tiles` clears/sets `critter_cage`
    /// (TileDrawing.cs:474/:5672) and reads the tables through
    /// `drawdata_furniture::cage_draw_data`; the G6
    /// `WorldFrameKey::cage_anim` slot hashes THIS animator's tables
    /// (`anim_key`).
    pub(crate) cages: tr_core::drawdata_cages::CritterCageAnimator,
    /// `Wiring`'s statics: the mech queue, the wire floods and the teleporter
    /// pads (`Wiring.cs`).
    pub(crate) wiring: tr_core::wiring::Wiring,
    pub(crate) wiring_step: FixedStepper,
    /// A09-0027 — `PortalHelper.FoundPortals[256, 2]`
    /// (`PortalHelper.cs:12,64-98`): the type-602 portal-gun pair table
    /// refreshed every tick by `portal_helper::update_portal_points`; `-1` =
    /// no portal for that owner/form.
    pub(crate) portal_points: [[i32; 2]; 256],
    /// `PortalHelper.anyPortalAtAll` (`PortalHelper.cs:24,94`).
    pub(crate) portal_any_at_all: bool,
    /// `PortalHelper.PortalCooldownForPlayers[256]` (`PortalHelper.cs:14`).
    pub(crate) portal_cooldown_players: [i32; 256],
    /// `PortalHelper.PortalCooldownForNPCs[Main.maxNPCs]` (`PortalHelper.cs:15`).
    pub(crate) portal_cooldown_npcs: [i32; 200],
    /// The tile-entity update pass (`TileEntity.PerformUpdates` — the
    /// logic sensors' per-tick scan, M7-TE-2).
    pub(crate) te_step: FixedStepper,
    /// The world-growth pass (`WorldGen.UpdateWorld`'s rate loops, M7-GROWTH-1).
    pub(crate) growth_step: FixedStepper,
    /// The saved hardmode ore tiers (`SavedOreTiers`, the altar smashes).
    pub(crate) ore_tiers: tr_core::ores::SavedOreTiers,
    /// Weather and raindrops (`Rain.MakeRain` / `Rain.Update`).
    pub(crate) rain: Rain,
    /// `Main._canShowMeteorFall` (`Main.cs:2745`, `HandleMeteorFall`
    /// `:67312-67330`): the latch raised while `spawnMeteor && time < 15000`
    /// and consumed in the `15000..=16200` window by the Meteor sky entity.
    pub(crate) can_show_meteor_fall: bool,
    /// The sandstorm's flying sand (`Sandstorm.EmitDust`).
    pub(crate) sand: crate::sand::Sand,
    // W4-d130 F1: no `snow` field — `Main.snowing()` is a static on the bare
    // `Main.rand` (the port's `rngs.global()`), not a per-consumer stream.
    /// `Main.dust` (`Main.cs:66985`): the 6001-slot pressure-gated pool —
    /// the wheel sparks and the sandstorm spawn/tick/draw through it
    /// (S1-E-1 phase 2); the `world_sim` drain feeds the cart's queued
    /// requests into it and the frame ticks/draws the client slots.
    pub(crate) dust: tr_core::particles::DustPool,
    /// W4-g11 union-exec (research/116 gap 4) — `Main.waterStyle`
    /// (`Main.cs:1204`): the STORED water style, written by `DrawWaters`
    /// (`:57475`, the port's `frame/draw.rs` liquid-alpha block); the
    /// `TeleportEffect` style-5 arm reads this static, NOT an inline
    /// `CalculateWaterStyle` recompute (a mid-frame biome change would
    /// flip the dust type).
    pub(crate) water_style: i32,
    /// `Main.ambientWaterfallX/Y/Strength` (`Main.cs:2383-2387`, stored by
    /// `WaterfallManager.cs:960-962`): the waterfall loop's (strength, x, y)
    /// that `Main.Ambience` reads every ¼ s. Honey falls never feed it
    /// (`WaterfallManager.cs:708`'s kind-14 skip).
    pub(crate) ambient_waterfall: (f32, f32, f32),
    /// `Main.ambientLavafallX/Y/Strength` (`Main.cs:2389-2393`, stored by
    /// `WaterfallManager.cs:963-965`): the lavafall loop's (strength, x, y).
    pub(crate) ambient_lavafall: (f32, f32, f32),
    /// `Main.ambientLavaX/Y/Strength` (`Main.cs:2395-2399`, stored by
    /// `oldDrawWater`'s scan — call `Main.cs:59130`, def `:59163`, writes
    /// `:59560-59562`): the pooled lava's (strength, x, y) - the lavafall
    /// loop's position pick and strength sum read it (`Main.Ambience`,
    /// `Main.cs:13761-13771`). `tr_core::retro_water::ambient_lava_scan`
    /// ports the scan and the frame's legacy-light tail runs it in
    /// Retro/Trippy (W4-g73 closeout); non-retro modes never write, so the
    /// triple keeps its declaration default (0, -1, -1) in (strength, x, y)
    /// order until a retro frame (`Main.cs:2395-2399`).
    pub(crate) ambient_lava: (f32, f32, f32),
    /// `Main.ambientCounter` — the ¼ s gate of `Main.Ambience`
    /// (`Main.cs:13739-13747`).
    pub(crate) ambient_counter: f32,
    /// Global wind (`Main.windSpeedCurrent`/`windSpeedTarget`/`windCounter`,
    /// `tr-core/src/wind.rs`) plus the `TileDrawing.Update` sway counters.
    pub(crate) wind: tr_core::wind::Wind,
    /// The shared 60 Hz world tick (M1.4-BG-22): the dayRate cluster — the
    /// `UpdateWeather` thunder arm, the ×dayRate wind walk,
    /// `Sandstorm.UpdateTime` — steps on this accumulator in
    /// `world_sim::weather::update_world_tick` (`Main.cs:17228-17231`).
    pub(crate) world_tick_step: FixedStepper,
    /// weather_383: the `Main.UpdateTime` half's own 60 Hz accumulator
    /// (`frame/world.rs::time_phase`). C# runs `UpdateTime` once per fixed
    /// game tick (`Main.cs:18087`), not per rendered frame, so the clock's
    /// rain/slime/event scheduling rides the same 60 Hz stepper as the
    /// weather half instead of the raw frame `dt`.
    pub(crate) time_step: FixedStepper,
    /// a13-main-01-2/-3: the world-update head's own 60 Hz accumulator.
    /// `Main.cs:18024-18026` (`DoUpdateInWorld_Inner`: `_gameUpdateCount++`
    /// then `AnimateBackgrounds`/`UpdateWorld_Gores`/`UpdateWorld_FloatingText`)
    /// runs once per *produced* world tick, delivered by the 60 Hz pacer — not
    /// once per rendered frame, which is what `update_world_frame` currently
    /// does (`app/frame/world.rs`). The tick lives there; the field is declared
    /// here because `impl App` in that file cannot add state, and the struct
    /// literals below (`App::new`) are the only construction sites.
    pub(crate) world_phase_step: FixedStepper,
    /// `Main.atmo` (`Main.cs:2701`): the atmosphere density
    /// `UpdateAtmosphereTransparencyToSkyColor` derives per draw
    /// (`Main.cs:61983`, formula `:63185-63199`); the ambient-sky creatures
    /// multiply their colour by it (`AmbientSky.cs:63`).
    pub(crate) atmo: f32,
    /// `Main.SceneMetrics` (`Main.cs:3021`): the per-frame sensor state
    /// `update_scene` derives; the ambience gates read its zone flags
    /// (`AmbienceServer.cs:77-84`).
    pub(crate) scene_metrics: tr_core::scene::SceneMetrics,
    /// The `AmbientSky` manager + `AmbienceServer` scheduler
    /// (`crates/tr-app/src/ambience.rs`). Its scheduler draws ride
    /// [`Self::rngs`]`::global()` — the bare-`Main.rand` stand-in
    /// (`Main.cs:17214-17216`), shared with chat commands and menu rolls.
    pub(crate) ambience: crate::ambience::Ambience,
    /// W4-f39 closeout: the Slime Rain sky (`SlimeSky : CustomSky`,
    /// `GameContent/Skies/SlimeSky.cs`) — the falling-slime background the
    /// event's own start/stop edges activate/drain (`Main.cs:64773`/
    /// `:64813`). Its private stream is world-seed-pinned (the c39
    /// `event_skies` deviation); the update rides the same pause-gated
    /// ambience phase as the `AmbientSky` manager (`SkyManager.Update`,
    /// `Main.cs:17139`).
    pub(crate) slime_sky: crate::slime_sky::SlimeSky,
    /// W4-f40: the `LanternSky : CustomSky` background lantern field
    /// (`crates/tr-app/src/render/lantern_sky.rs`). Its private RNG draws on
    /// no named stream (the C#'s `_random`, `LanternSky.cs:71`); the
    /// activate/deactivate edges ride `world_events::update_time_lanterns`.
    pub(crate) lantern_sky: crate::render::lantern_sky::LanternSky,
    /// W4-f40: the `LanternSky`'s 60 Hz accumulator (`SkyManager.Update`
    /// runs once per world update, `Main.cs:17139`; the ambience precedent).
    pub(crate) lantern_sky_step: FixedStepper,
    pub(crate) tree_wind_counter: f64,
    pub(crate) grass_wind_counter: f64,
    /// `TileDrawing._sunflowerWindCounter` (`TileDrawing.cs:374`): the sunflower's
    /// own sway counter — the flower never rides the grass one (its special pass
    /// reads `_sunflowerWindCounter`, `TileDrawing.cs:8918`). C# advances it per
    /// world-update tick (`TilesRenderer.Update()` in `Main.DoUpdateInWorld_Inner`,
    /// `Main.cs:17812`), so [`Self::sunflower_wind_step`] steps it on the
    /// 60 Hz accumulator alongside the grass/tree/vine counters
    /// (`app/frame/draw.rs`, all four in the same 60 Hz stepper).
    pub(crate) sunflower_wind_counter: f64,
    /// The 1/60 stepper that ticks [`Self::sunflower_wind_counter`] — the port
    /// shape of C#'s per-world-update advance (`TileDrawing.Update`).
    pub(crate) sunflower_wind_step: FixedStepper,
    /// `TileDrawing._vineWindCounter` (`TileDrawing.cs:375`): the vine
    /// strips' own sway counter (`DrawVineStrip` reads it, `:9041`). C#
    /// advances it in the same `TileDrawing.Update` as the sunflower's, so
    /// it rides the same 60 Hz accumulator (S1-G-1).
    pub(crate) vine_wind_counter: f64,
    /// `Main.gore[601]` (`Main.cs:66990`): the gore pool, ticked by
    /// `UpdateWorld_Gores` (`Main.cs:17971-17996`) after the NPCs and before
    /// the projectiles (`:17767-17775`). Its collision probes are injected once
    /// at init through [`crate::gore_seam::AppGoreCollision`].
    pub(crate) gore: tr_core::gore::GorePool,
    /// `Main._ambientWindSys` (`Main.cs:18091`): the graveyard wind-gore
    /// spawner (`GameContent/AmbientWindSystem.cs`), own seeded stream.
    pub(crate) ambient_wind: crate::world_sim::ambient_wind::AmbientWindSystem,
    /// The per-frame `Lighting.AddLight` list pair (`LightingEngine.cs:36-38`):
    /// `_perFrameLights` / `_oldPerFrameLights`. The light pass reads the
    /// previous frame's list (`LightingEngine.cs:210-214`), so `end_frame` must
    /// run once per frame after every source has contributed.
    pub(crate) entity_lights: crate::entity_lights::EntityLights,
    /// `Main.essScale` / `Main.essDir` (`Main.cs:624-626`): the essence
    /// flicker scale, seeded 1.0 / -1 (`Main.cs:624-626`), drifting
    /// 0.7..1.0 once per draw pass (`:62264-62277`,
    /// `item_lights::update_ess_scale`). The step-time light arms read it.
    pub(crate) ess_scale: f32,
    pub(crate) ess_dir: i32,
    /// `Main.liquidAlpha` (`Main.cs:1202`): the per-water-style cross-fade the
    /// `DrawWaters` ramp drives (`Main.cs:57476-57489`); the liquid and
    /// waterfall passes consume it. Zeros, like the original's allocation
    /// (`Main.cs:1202`), so the liquids fade in over the first frames.
    pub(crate) liquid_alpha: [f32; 15],
    /// World item drops (`Terraria.Item` first pass).
    pub(crate) items: Vec<ItemDrop>,
    /// `Main._rngs` (`Main.cs:1294-1295`): the `Main.SwapRandom` named streams,
    /// one `UnifiedRandom` per stage key, all seeded from the world seed
    /// (`:3210-3212`). Stages take their stream from here instead of reading a
    /// shared `Main.rand` (`app/rng.rs`).
    pub(crate) rngs: NamedRngs,
    pub(crate) item_step: FixedStepper,
    pub(crate) dust_step: FixedStepper,
    /// Remaining seconds of the current held-item swing.
    pub(crate) swing: f32,
    /// The swing's `useStyle` — the held item's at the swing start
    /// (`Player.cs:4449`'s `ApplyItemAnimation` carries it).
    pub(crate) swing_style: u8,
    /// The held item's kind at the swing start (`ItemCheck`'s held-item
    /// emitters read it every animation tick, `Player.cs:43260-43261`; the
    /// slot may already be zeroed on the consume tick).
    pub(crate) swing_kind: u16,
    /// The aim angle (the mouse direction, radians) the shooting/throwing
    /// styles read — `Player.itemRotation`'s source for useStyle 5.
    pub(crate) swing_aim: f32,
    /// The shot-fired latch of the current swing (`ItemTimeIsZero` fires
    /// once per use — the refire waits for the next `TryStartUse`).
    pub(crate) shot_fired: bool,
    /// The swing's full duration (`Player.itemAnimationMax` in seconds); the
    /// body-row thirds and the hand key read `swing / swing_max`.
    pub(crate) swing_max: f32,
    /// The Snake Band's repeat-swing latch: the current whip throw is the
    /// `withAudioVisualFeedback = false` refire (`Player.cs:42729` →
    /// `ItemCheck_Shoot`'s `:48668-48682` variant). Set by the repeat-swing
    /// trigger, consumed by the whip fire arm.
    pub(crate) whip_snake_refire: bool,
    /// Use-button edges for the non-`autoReuse` gates; refreshed every frame
    /// like `Player.releaseUseItem` (`Player.cs:42822`).
    pub(crate) place_prev_down: bool,
    pub(crate) place_released: bool,
    pub(crate) mine_prev_down: bool,
    pub(crate) mine_released: bool,
    /// `Player.itemTime` in seconds: the action accumulator inside a swing
    /// (`Player.cs:3002`, declared in the field block); placement re-fires
    /// whenever it hits zero.
    pub(crate) item_time: f32,
    /// `Player.itemTimeMax` in seconds (`Player.cs:3004`): the armed action
    /// timer (`SetItemTime` writes `itemTime = itemTimeMax = frames`,
    /// `:4400-4401`), scaled alongside `item_time` by `UndoSlowMagicUse`
    /// (`:52622`).
    pub(crate) item_time_max: f32,
    /// `Player.toolTime` in seconds (`Player.cs:3006`): the mining-action
    /// cadence. `ItemCheck_StartActualUse` arms 1 tick for the tools
    /// (`Player.cs:52386`); the per-tick block mirrors `itemTime`
    /// while not channeling, or counts down to `useTime - 1` on a channel
    /// drill (`Player.cs:43576-43587`). The pick hit fires at
    /// `toolTime == 0 && itemAnimation > 0 && controlUseItem`
    /// (`Player.cs:45608`/`:45626`).
    pub(crate) tool_time: f32,
    /// `Player.hitTile` (`Player.cs`, the `HitTile` field; `HitTile.cs:9`) —
    /// the mining damage book: per-cell accumulated damage, 100 breaks the
    /// tile (`Player.PickTile` `Player.cs:53769`), 60-tick TTL decay.
    pub(crate) hit_tile: tr_core::hit_tile::HitTile,
    /// `Player.hitReplace` (`Player.cs:1660`) — the block-swap damage book
    /// (`PlaceThing_TryReplacingTiles`, `:39857-39873`): a SECOND `HitTile`,
    /// independent of the mining book; `ClearMiningCacheAt` clears both
    /// (`:53846-53850`).
    pub(crate) hit_replace: tr_core::hit_tile::HitTile,
    /// `Player.poundRelease` (`Player.cs:1502`): the hammer's pound latch.
    /// Set on the use-button release (`Player.cs:45635-45638`), consumed by
    /// `ItemCheck_UseMiningTools_TryPoundingTile` (`:45969-46311`) on the
    /// next press; cleared when the cursor tile is not a hammer target
    /// (`:45608-45615`) or the pound refuses (`:45976-45985`).
    pub(crate) pound_release: bool,
    /// `ItemCheck_UseMiningTools_ActuallyUseMiningTool`'s `out canHitWalls`
    /// (`Player.cs:45650`) — the mining tick's wall-pass gate, read by the
    /// `:45639-45643` wall pass in `update_editing`. True unless a matching
    /// tool hit its tile (`:45656-45659`), the tile is `tileHammer`
    /// (`:45667`) or the pound arm ran (`:45986`).
    pub(crate) mining_can_hit_walls: bool,
    /// Coin purse value in copper coins.
    pub(crate) coins: u64,
    /// The 1000-slot projectile pool (`Main.projectile`, `projectile.rs`).
    pub(crate) projectiles: ProjectilePool,
    /// `Main.LocalGolfState` (`Main.cs:1807`, `GolfState.cs:6-173`): the
    /// per-client golf scoring state — the hit records, the score timer and
    /// the last-hit-ball tracking. `Update()` rides the player stepper's
    /// head (`Main.cs:17219` runs before `UpdatePlayers`); the cup scoring
    /// and the strike's `RecordSwing` run pool-side
    /// (`projectile_ai_golf.rs`, S1-P-i55).
    pub(crate) golf_state: tr_core::golf_state::GolfState,
    /// `Player.lostCoins`/`lostCoinString` + the last death text — the
    /// death screen's "Dropped coins" line (`Main.cs:45333-45338`).
    pub(crate) lost_coins: u64,
    pub(crate) lost_coin_string: String,
    /// The full death broadcast text (`{name} {text}`).
    pub(crate) death_text: String,
    /// `Main._framesWithRespawnSkipAvailable`: the death screen's
    /// "{InputTrigger_Jump} to skip" prompt's ramp counter
    /// (`Main.cs:45347-45378`) — counts up while the skip is allowed and
    /// zeroes otherwise (the C# counts it inside `DrawDeathText`).
    pub(crate) respawn_skip_frames: i32,
    /// `Player.AllowsRespawnTimerSkip()` for this frame, computed on the world
    /// tick beside `UpdateDead` (`Player.cs:16919`) — the gate the prompt's
    /// counter follows.
    pub(crate) respawn_skip_available: bool,
    /// `Main.invasionProgress*` (`Main.cs:2031-2037`): the invasion bar's
    /// state — the points, the max, the icon (the group + 3), the 160-tick
    /// display timer, the fade alpha and the near-invasion flag.
    pub(crate) invasion_progress: i32,
    pub(crate) invasion_progress_max: i32,
    pub(crate) invasion_progress_icon: i32,
    /// `Main.invasionProgressWave` (`Main.cs:2037`) — the moon-event wave
    /// number; `0` selects `DrawInvasionProgress`'s `Game.WaveCleared` arm
    /// (`:47806`), `> 0` the `Game.WaveMessage` arm (`:47782`).
    pub(crate) invasion_progress_wave: i32,
    pub(crate) invasion_progress_display_left: i32,
    pub(crate) invasion_progress_alpha: f32,
    pub(crate) invasion_progress_near: bool,
    /// `NPCDamageTracker._activeTrackers` + `_recentFinishedTrackers`
    /// (`GameContent/NPCDamageTracker.cs`): the invasion / moon / boss
    /// damage trackers (audit 4 c25349/c25350). Started by
    /// `StartInvasion` (`Main.cs:66303`) and the moon starters
    /// (`:11297`/`:11316`), ticked once per NPC pass (`:18196`).
    pub(crate) npc_damage_trackers: crate::npc_damage_tracker::NpcDamageTrackerSet,
    /// `Main.musicPitch` (`Main.cs:778`, static init 0f; no reset in 1.4.6.2):
    /// the music-box / instrument pitch the `58 InstrumentSound` client arm
    /// stores (`MessageBuffer.cs:2748`) and the case-2 music styles read back
    /// (`LegacySoundPlayer.cs:638`). W4-g49.
    pub(crate) music_pitch: f32,
    /// `WorldGen.tGood/tEvil/tBlood` (`WorldGen.cs:4180-4184`, the world-evil
    /// census percentages): the `57 Unknown57` client store
    /// (`MessageBuffer.cs:2634-2636`). Transient census (recomputed by
    /// `WorldGen.CountTiles` `:71156-71169`, not .wld-saved) — the App-field
    /// standing-in for the WorldGen statics. The Dryad world-status report
    /// (`Lang.GetDryadWorldStatusDialog`, `Lang.cs:251-293`) reads them. W4-g49.
    pub(crate) world_evil_good: u8,
    pub(crate) world_evil_evil: u8,
    pub(crate) world_evil_blood: u8,
    /// The placed tombstones' epitaphs keyed by the tile anchor
    /// (vanilla stores the text in the projectile's `miscText` and then the
    /// tile render reads it — `Projectile.miscText`).
    pub(crate) tomb_texts: Vec<(i32, i32, String)>,
    pub(crate) projectile_step: FixedStepper,
    /// `TR_THROW` debug hook: throw one shuriken at startup.
    pub(crate) dev_throw: bool,
    /// `TR_SUMMON` debug hook: spawn the Hornet + Frost Hydra draw pair.
    pub(crate) summon_shot: bool,
    /// G6: identity of the last world instance range; a hit lets the frame reuse it.
    pub(crate) world_key: Option<WorldFrameKey>,
    /// `Main.hellBlackBoxBottom` (`Main.cs:2661`, `private float`, not static):
    /// world Y of the hell floor line the previous frame's magma pass
    /// produced, clamping the underworld black box. It is
    /// written after the box draws, so the box always consumes the previous frame's
    /// value (0 on the first frame — a negative height draws nothing, like XNA).
    pub(crate) hell_black_box_bottom: f32,
    /// `Main.undergroundBackground`/`oldUndergroundBackground`/`ugBackTransition`
    /// (`Main.cs:570`/`:572`/`:1262`): the cavern style latch + cross-fade, stepped
    /// once per `DrawBackground` (W4-g72 final — the pick reads the rolled cave arrays
    /// + `scene_metrics`; the fade overlay draws stay atlas-blocked).
    /// (`Main.cs:54288-54300`/`:55686-55696`): the cavern style latch + cross-fade,
    /// carried across frames like `hellBlackBoxBottom`. The g72e 14-arg
    /// `draw_background` consumes it (`&mut`); the layer callback threads
    /// this field (W4-g72 closeout delta 64d §2 — `bg_styles::UgBackState`
    /// lands with the g72 lane).
    pub(crate) ug_back: crate::render::bg_styles::UgBackState,
}

/// G6: everything the world instance range (sky strips, tiles, walls, dark rects)
/// depends on, compared bit-exactly. A hit keeps the previous frame's instances and
/// only redraws the UI; the light map has its own cache (D2) inside `LightMap`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct WorldFrameKey {
    /// Camera floored to its tile: sub-tile pans keep the world range (the GPU
    /// transform moves it) while the background range is rebuilt every frame.
    pub(crate) cam_tile: [i32; 2],
    pub(crate) zoom: u32,
    pub(crate) screen: [u32; 2],
    pub(crate) sky_light: [u32; 3],
    pub(crate) hell_glow: u32,
    /// `LightParams::identity()`: every tile-light parameter (mouseTextColor,
    /// demon torch, disco, shimmer...) in one value.
    pub(crate) light_params: u64,
    pub(crate) light_mode: u32,
    /// Non-zero only for modes whose light depends on time ("Trippy").
    pub(crate) anim: u32,
    /// Player position/animation identity; the player is part of the world range.
    pub(crate) player_key: u32,
    /// Hash of all NPC positions/animations.
    pub(crate) npc_key: u32,
    /// Item drops and their ground-bob step.
    pub(crate) items_key: u32,
    /// Held item kind + swing phase.
    pub(crate) hand_key: u32,
    /// Light-map generation; a recompute (D3) changes tile tints.
    pub(crate) light_generation: u64,
    /// `LightStyle::brightness` (`Lighting.cs:108-116`): the Darkness debuff's
    /// `blind` flag drops `GlobalBrightness` 1.2 → 1.0, and `shade` multiplies
    /// every tile tint by it — an HUD-buff input inside the cached world range,
    /// so it must ride the key (S1-H-15).
    pub(crate) brightness: u32,
    /// Waterfall animation frames + visible-list revision (0 when none visible).
    pub(crate) waterfall: u64,
    /// S1-G-1f: `TileAnimator::anim_key()` — the animated-tile rows/counters
    /// and the weather-vane bob (`Main.AnimateTiles`, `Main.cs:18516-19304`)
    /// that `draw_tiles` feeds `draw_data`/`case_draw_data`. Zero unless an
    /// animated kind is active in the view rect, so animator-free worlds
    /// keep the pre-wiring cache behaviour bit-for-bit (the waterfall key's
    /// convention).
    pub(crate) tile_anim: u64,
    /// W4-d58: `chest::chest_frame_key()` — every live chest's anchor + lid
    /// frame (`Main.chest[i].frame`, `Chest.cs:86`), which the chest rewrite
    /// (`CacheSpecialDraws_Part2`, `TileDrawing.cs:4289-4330`) folds into the
    /// source rects inside the cached world range. Zero unless a BasicChest
    /// tile (21/467) is active in the view rect, so chest-free worlds keep
    /// the pre-wiring cache behaviour bit-for-bit (the `tile_anim`
    /// convention). The lid animator ticks on the world step
    /// (`Chest.UpdateChestFrames`, `Main.cs:17810`), so an opening/closing
    /// chest changes this while the camera stands still.
    pub(crate) chest_frames: u64,
    /// W4-f14: `CritterCageAnimator::anim_key()` — the `Main.*CageFrame`
    /// tables the cage arms' `addFrY` rewrites read
    /// (TileDrawing.cs:5629-5907). Zero unless a cage kind is active in
    /// the view rect (the `tile_anim` convention).
    pub(crate) cage_anim: u64,
    /// Remote peers' smoothed positions/animations and the NPC smoothing
    /// accumulators: the networked entities drawn inside the cached world
    /// range. Zero in single-player (the offsets are zero and no peers).
    pub(crate) net_key: u32,
    /// W4-g80: the 83 herb-maturity sheet swap's weather inputs that the
    /// light key does not already carry — `Main.cloudAlpha`'s zero/non-zero
    /// gate and the deathweed moon gate (`blood_moon || moonPhase == 0`),
    /// plus the fireblossom `time > 40500` gate. `day_time`/`raining`/`time`
    /// already ride `light_params`. Zero unless an herb 83 is active in the
    /// view rect, so herb-free worlds keep the pre-wiring cache behaviour
    /// bit-for-bit (the vine-grid key's convention).
    pub(crate) herb_weather: u32,
    /// W4-g12: `DrawGoreBehind`'s drip slots draw inside the cached world
    /// range (the behind-tiles seam), so their state rides the key — a
    /// hash of every back-eligible (`is_back_slot`) slot's position/frame/
    /// alpha/scale/rotation/type. Zero while no drip slot draws (the
    /// waterfall convention: gore-free frames keep the pre-wiring cache
    /// behaviour). The pass latch `Main.drawBackGore` (`Main.cs:22292-22306`)
    /// is consumed inside the tile pass and re-latched by the front `DrawGore`
    /// walk after it, so it is folded into the key as its low bit
    /// (`back_gore_key`): a steady drip keeps a stable key and reuses the
    /// cached range, and only the latch transition forces a rebuild.
    pub(crate) back_gore: u64,
    /// W4-d70: `MoonLordScreenShaderData.LatestFilterStrength` — the Moon Lord
    /// parts' `GetMoonLordColoring` tint (`Main.cs:26325`) rides the cached
    /// world range. Zero unless a Moon Lord part is present, so Moon-Lord-free
    /// worlds keep the pre-wiring cache behaviour bit-for-bit (the tile_anim
    /// key's convention).
    pub(crate) moon_lord_strength: u32,
    pub(crate) world_revision: u64,
    /// `Main.gfxQuality` (`TileDrawing.cs:479-486` rebuilds the sliced-block
    /// light thresholds from it every Draw): the quality selects the 9-slice draw
    /// arm (different pixels), so the adaptive quality must ride the key.
    pub(crate) gfx_quality: u32,
    /// W4-d127 — the WoF draw inputs inside the cached world range: the
    /// mouth clock (`Main.wofDrawFrameIndex`, `Main.cs:844`), the band
    /// statics (`wofDrawAreaTop/Bottom`, `Main.cs:840`/`:842`) and the tongue
    /// gate (`Player.tongued`). Non-zero only while a wall lives, so
    /// wall-free worlds keep the pre-wiring cache behaviour bit-for-bit
    /// (the waterfall/tile_anim key convention).
    pub(crate) wof_key: u64,
}

impl WorldFrameKey {
    /// The `back_gore` input: one hash over the back-eligible drip slots
    /// (`Main.cs:22270`'s per-slot gate), every field its quad
    /// reads. Order is the pool walk order (slot index ascending). The low
    /// bit is the pass-level `Main.drawBackGore` latch the tile pass consumes
    /// this frame (`Main.drawBackGore` reset at `Main.cs:22295` and set at
    /// `:22302-22305`; `draw_behind` clears it, render/gore.rs), re-latched
    /// by the front `DrawGore` walk after the tile pass. The slot hash rides
    /// the upper 63 bits: a steady drip keeps a stable key (cache reuse),
    /// while the one-frame latch transition (the onboarding frame drawn with
    /// the latch still false) changes the key and forces the single rebuild
    /// that paints the behind pass. Zero while no back-eligible slot exists.
    pub(crate) fn back_gore_key(pool: &tr_core::gore::GorePool) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut any = false;
        for i in 0..tr_core::gore::GORE_SLOTS {
            let g = pool.slot(i);
            if !crate::render::gore::is_back_slot(g) {
                continue;
            }
            any = true;
            i.hash(&mut h);
            g.gore_type.hash(&mut h);
            g.position.x.to_bits().hash(&mut h);
            g.position.y.to_bits().hash(&mut h);
            g.rotation.to_bits().hash(&mut h);
            g.scale.to_bits().hash(&mut h);
            g.alpha.hash(&mut h);
            g.frame.current_column.hash(&mut h);
            g.frame.current_row.hash(&mut h);
            g.frame.column_count.hash(&mut h);
            g.frame.row_count.hash(&mut h);
        }
        if any {
            // Low bit = the `Main.drawBackGore` latch the tile pass consumes
            // this frame; the slot hash rides the upper 63 bits so a steady
            // drip reuses the cached range and only the latch transition
            // invalidates it (c2193 / a13-draw-04-1).
            (h.finish() << 1) | crate::render::gore::back_gore_latch() as u64
        } else {
            0
        }
    }
}

#[cfg(test)]
mod frame_key {
    use super::*;

    /// S1-H-15: the Darkness debuff's `blind` flag drops `LightStyle::brightness`
    /// 1.2 → 1.0 (`Lighting.cs:108-116`) and `LightStyle::shade` multiplies every
    /// tile tint by it, so the brightness rides the G6 `WorldFrameKey` — two
    /// frames that differ only in the blind state must not share a cached world
    /// range. (The buff bar itself redraws in the uncached UI pass; chat and the
    /// emote wheel have no draw path yet — S1-E-26 — so the buff bar's world-input
    /// is the only HUD key this frame needs.)
    #[test]
    fn blind_brightness_changes_the_frame_key() {
        let key = crate::app::frame::draw::brightness_key;
        assert_ne!(key(1.2), key(1.0), "blind's GlobalBrightness drop must change the key");
        assert_eq!(key(1.2), key(1.2), "an unchanged brightness must not");
    }

    /// S1-G-1f key-coverage witness: the wired tile animator's state rides
    /// the cached world range (`draw_tiles` feeds `animation_row`/counters
    /// into `draw_data`/`case_draw_data`), so two frames that differ only
    /// in animator state must not share a cached range. The key input is
    /// `TileAnimator::anim_key()` — this pins that a changed animation row,
    /// counter or bobframe changes it.
    #[test]
    fn tile_animator_state_changes_the_frame_key() {
        let key = |tile_anim: u64| WorldFrameKey {
            cam_tile: [0, 0],
            zoom: 0,
            screen: [0, 0],
            sky_light: [0, 0, 0],
            hell_glow: 0,
            light_params: 0,
            light_mode: 0,
            anim: 0,
            player_key: 0,
            npc_key: 0,
            items_key: 0,
            hand_key: 0,
            light_generation: 0,
            brightness: 0,
            waterfall: 0,
            tile_anim,
            chest_frames: 0,
            cage_anim: 0,
            net_key: 0,
            herb_weather: 0,
            back_gore: 0,
            moon_lord_strength: 0,
            world_revision: 0,
            gfx_quality: 0,
            wof_key: 0,
        };
        let mut a = tr_core::drawdata_anim::TileAnimator::new();
        let k0 = key(a.anim_key());
        let mut rng = tr_core::UnifiedRandom::new(1);
        a.animate_tiles(0.5, &mut rng, false);
        let k1 = key(a.anim_key());
        assert_ne!(k0, k1, "one animator tick must change the key");
        assert_eq!(k1, key(a.anim_key()), "an unchanged animator must not");
        // The bobframe alone (a draw input the rows/counters never show)
        // must ride the key too.
        let before = a.anim_key();
        a.weather_vane_bobframe += 1;
        assert_ne!(before, a.anim_key(), "the weather-vane bob rides the key");
    }

    /// W4-g34 union key-coverage witness (WRITTEN NOT RUN — f14's
    /// `cage_animator_state_changes_the_frame_key` adapted from the
    /// dedicated `cage_anim` slot to the `tile_anim` FNV-mix form,
    /// research/197 §2.4/§5): the cage animator's tables ride the cached
    /// world range (`draw_tiles` feeds `frame_of` into the cage arms'
    /// addFrY rewrites), so two frames that differ only in cage state must
    /// not share a cached range; the closed gate keeps the key (the
    /// pre-wiring cache behaviour for cage-free views).
    #[test]
    fn cage_animator_state_changes_the_frame_key() {
        // The production frame/draw.rs mix: one extra FNV round per cage-key byte.
        let mix = crate::app::frame::draw::mix_cage_anim_key;
        let mut a = tr_core::critter_cage_anim::CritterCageAnimator::new();
        let k0 = mix(0, a.anim_key());
        let mut rng = tr_core::UnifiedRandom::new(1);
        a.animate(true, &mut rng);
        let k1 = mix(0, a.anim_key());
        assert_ne!(k0, k1, "one open-gate cage tick must change the key");
        assert_eq!(k1, mix(0, a.anim_key()), "an unchanged animator must not");
        // The closed gate draws nothing — the key holds.
        a.animate(false, &mut rng);
        assert_eq!(k1, mix(0, a.anim_key()), "the closed gate keeps the key");
    }

    /// c2194/c2195 — headless `App::new` over a scratch 64x64 world (the
    /// bug21 pattern); `None` when the retail Content junction is absent.
    /// Returns `(app, world_seed, scratch_dir)` so the test can clean up.
    fn boot_app_for_witness(tag: &str) -> Option<(App, u64, PathBuf)> {
        let content = find_content_dir()?;
        assets::set_content_dir(content.clone());
        let dir = std::env::temp_dir().join(format!("tr-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join("Witness.trwld");
        let mut w = World::new("Witness".into(), 64, 64);
        w.compute_column_surface();
        let seed = w.seed;
        save::save(&path, &w, &save::WorldSide::default()).ok()?;
        let (mut world, sections) = load_world(&path).ok()?;
        let (atlas, font_atlas, lookups, stats) = build_atlas_reusing_static(
            &mut world,
            &content.join("Images"),
            &mut None,
            &mut None,
        )
        .ok()?;
        let app = App::new(
            settings::Settings::default(),
            world,
            sections,
            path,
            atlas,
            font_atlas,
            lookups,
            stats,
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        Some((app, seed, dir))
    }

    /// c2194 — behavioural warm-up witness (replaces the old `include_str!`
    /// source greps): `Main.cs:7086-7093` warms the cage tables once at boot
    /// with 3600 `AnimateTiles_CritterCages()` ticks, and world entry never
    /// resets or re-warms them (`Main.cs:8393-8394` is the boot-only
    /// `tileFrame` clear; `LoadWorld`/`clearWorld` leave both animators
    /// alone). The real `App::new` replays the warm-up on a fresh
    /// world-seeded clone, so the App's tables equal a standalone
    /// `CritterCageAnimator::new(seed)` and survive `enter_loaded_world`.
    #[test]
    fn the_app_warm_up_uses_a_fresh_clone_and_world_entry_keeps_the_tables() {
        let _env = super::tr_hooks::ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((mut app, seed, dir)) = boot_app_for_witness("c2194") else {
            eprintln!("no assets/Content junction: skipping the cage warm-up witness");
            return;
        };
        let warm = tr_core::drawdata_cages::CritterCageAnimator::new(seed as i32);
        assert_eq!(
            app.cages.anim_key(),
            warm.anim_key(),
            "App::new replays the 3600-tick warm-up on a fresh world-seeded clone (Main.cs:7088-7093)"
        );
        assert_ne!(
            app.cages.anim_key(),
            tr_core::drawdata_cages::CritterCageAnimator::zeroed().anim_key(),
            "the warm-up ran: the tables are not the bare zero allocation"
        );
        // Advance both live animators, then run the shared world-entry tail:
        // PROCESS state must survive it unchanged.
        let mut rng = tr_core::UnifiedRandom::new(7);
        app.cages.critter_cage = true;
        app.cages.animate_critter_cages(&mut rng);
        app.cages.critter_cage = false;
        app.tile_anim.animate_tiles(0.5, &mut rng, false);
        let cages_before = app.cages.anim_key();
        let tiles_before = app.tile_anim.anim_key();
        app.enter_loaded_world();
        assert_eq!(app.cages.anim_key(), cages_before, "world entry keeps the cage tables");
        assert_eq!(app.tile_anim.anim_key(), tiles_before, "world entry keeps tileFrame/tileFrameCounter");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// c2195 — behavioural world-entry witness (replaces the old
    /// `include_str!("../main.rs")` source grep): `enter_loaded_world` is the
    /// shared world-install tail every route calls (boot `playWorldCallBack`,
    /// `swap_world`, the net client install). On a freshly built App it must
    /// close the lobby/front, unpause the sim and arm `Player.Spawn`'s
    /// 10-frame instant background transition.
    #[test]
    fn enter_loaded_world_installs_the_live_world_state() {
        let _env = super::tr_hooks::ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some((mut app, _seed, dir)) = boot_app_for_witness("c2195") else {
            eprintln!("no assets/Content junction: skipping the world-entry witness");
            return;
        };
        assert!(app.menu.is_some(), "the boot App opens the lobby");
        app.game_paused = true;
        app.bg_instant = 0;
        app.enter_loaded_world();
        assert!(app.menu.is_none(), "world entry closes the legacy lobby");
        assert!(app.front.is_none(), "world entry clears any front screen");
        assert!(!app.game_paused, "world entry unpauses the sim");
        assert_eq!(app.bg_instant, 10, "Player.Spawn arms the 10-frame instant background transition");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// W4-d58 key-coverage witness: the chest lid frames feed the chest
    /// rewrite inside the cached world range (`CacheSpecialDraws_Part2`,
    /// `TileDrawing.cs:4309-4320`), so two frames that differ only in a
    /// chest's lid state must not share a cached range. The key input is
    /// `chest::chest_frame_key()` — this pins that the i43 animator's
    /// open/close walk changes it while everything else stands still.
    #[test]
    fn chest_lid_state_changes_the_frame_key() {
        let key = |chest_frames: u64| WorldFrameKey {
            cam_tile: [0, 0],
            zoom: 0,
            screen: [0, 0],
            sky_light: [0, 0, 0],
            hell_glow: 0,
            light_params: 0,
            light_mode: 0,
            anim: 0,
            player_key: 0,
            npc_key: 0,
            items_key: 0,
            hand_key: 0,
            light_generation: 0,
            brightness: 0,
            waterfall: 0,
            tile_anim: 0,
            chest_frames,
            cage_anim: 0,
            herb_weather: 0,
            back_gore: 0,
            moon_lord_strength: 0,
            wof_key: 0,
            net_key: 0,
            world_revision: 0,
            gfx_quality: 0,
        };
        let mut chests = vec![crate::chest::WorldChest {
            tile: (10, 20),
            ..Default::default()
        }];
        let k0 = key(crate::chest::chest_frame_key(&chests));
        // One open tick: counter 1 → frame 1 (the +38 half-open row).
        crate::chest::update_chest_frames(&mut chests, &[0]);
        let k1 = key(crate::chest::chest_frame_key(&chests));
        assert_ne!(k0, k1, "an opening lid must change the key");
        assert_eq!(k1, key(crate::chest::chest_frame_key(&chests)), "a still lid must not");
        // Nine more ticks reach frame 2 (+76); the close walk returns to 0.
        for _ in 0..9 {
            crate::chest::update_chest_frames(&mut chests, &[0]);
        }
        let k2 = key(crate::chest::chest_frame_key(&chests));
        assert_ne!(k1, k2, "the fully open lid differs from half-open");
        for _ in 0..10 {
            crate::chest::update_chest_frames(&mut chests, &[]);
        }
        assert_eq!(k0, key(crate::chest::chest_frame_key(&chests)), "closed again = k0");
    }

    /// W4-f14 drawdata-cage witness: the drawdata animator's frame tables
    /// ride the cached world range (`draw_tiles` feeds `frame_of` into the
    /// cage arms' addFrY rewrites). This is distinct from the simulation
    /// animator witness above: it pins the drawdata_cages implementation and
    /// its closed-gate behavior.
    #[test]
    fn drawdata_cage_animator_state_changes_the_frame_key() {
        let key = |cage_anim: u64| WorldFrameKey {
            cam_tile: [0, 0],
            zoom: 0,
            screen: [0, 0],
            sky_light: [0, 0, 0],
            hell_glow: 0,
            light_params: 0,
            light_mode: 0,
            anim: 0,
            player_key: 0,
            npc_key: 0,
            items_key: 0,
            hand_key: 0,
            light_generation: 0,
            brightness: 0,
            waterfall: 0,
            tile_anim: 0,
            cage_anim,
            chest_frames: 0,
            herb_weather: 0,
            back_gore: 0,
            moon_lord_strength: 0,
            wof_key: 0,
            net_key: 0,
            world_revision: 0,
            gfx_quality: 0,
        };
        let mut a = tr_core::drawdata_cages::CritterCageAnimator::zeroed();
        let k0 = key(a.anim_key());
        a.critter_cage = true;
        let mut rng = tr_core::UnifiedRandom::new(1);
        a.animate_critter_cages(&mut rng);
        let k1 = key(a.anim_key());
        assert_ne!(k0, k1, "one open-gate cage tick must change the key");
        assert_eq!(k1, key(a.anim_key()), "an unchanged animator must not");
        // The closed gate draws nothing — the key holds (the pre-wiring
        // cache behaviour for cage-free views).
        a.critter_cage = false;
        a.animate_critter_cages(&mut rng);
        assert_eq!(k1, key(a.anim_key()), "the closed gate keeps the key");
    }

    /// W4-g80 key-coverage witness: the 83 herb-maturity sheet swap reads
    /// weather the light key does not carry (`cloudAlpha > 0`, the deathweed
    /// moon gate, the fireblossom `time > 40500` gate), so two frames that
    /// differ only in those gates must not share a cached world range while
    /// an herb 83 is in view. The key input is the three-gate bitmask.
    #[test]
    fn herb_weather_gates_change_the_frame_key() {
        let key = crate::app::frame::draw::herb_weather_key;
        // bit 0 = waterleaf gate (raining || cloudAlpha > 0), bit 1 = the
        // deathweed moon gate, bit 2 = time > 40500 (fireblossom), bit 3 =
        // Main.raining (the style-5 `!raining` dry gate).
        assert_eq!(key(true, false, 0.0, false, 1, 0.0), 0, "no gate set");
        assert_eq!(key(true, false, 1.0, false, 1, 0.0), 1, "cloudAlpha > 0 is bit 0");
        assert_eq!(key(true, false, 0.0, true, 1, 0.0), 2, "blood moon is bit 1");
        assert_eq!(key(true, false, 0.0, false, 0, 0.0), 2, "new moon is bit 1");
        assert_eq!(key(true, false, 0.0, false, 1, 40501.0), 4, "time > 40500 is bit 2");
        assert_eq!(key(true, true, 0.0, false, 1, 0.0), 9, "raining sets bits 0 and 3");
        assert_eq!(key(false, true, 1.0, true, 0, 50000.0), 0, "no herb 83 in view keeps 0");
    }

    /// W4-g12 key-coverage witness: `DrawGoreBehind`'s drip quads draw
    /// inside the cached world range, so a drip's motion/frame/alpha must
    /// change `back_gore`; a gore-free pool keeps the key at 0 (the
    /// waterfall convention — the pre-wiring cache behaviour survives).
    #[test]
    fn w4_g12_back_gore_state_changes_the_frame_key() {
        let mut pool = tr_core::gore::GorePool::new();
        assert_eq!(WorldFrameKey::back_gore_key(&pool), 0, "no gores, no key");
        // A hanging drip (type 706, row 3 — outside the fall frames).
        let g = pool.slot_mut(0);
        g.active = true;
        g.gore_type = 706;
        g.frame = tr_core::gore::SpriteFrame::new(1, 15);
        g.frame.current_row = 3;
        g.position = glam::Vec2::new(100.0, 200.0);
        let k0 = WorldFrameKey::back_gore_key(&pool);
        assert_ne!(k0, 0, "a live drip rides the key");
        // Motion changes it.
        pool.slot_mut(0).position.x += 1.0;
        let k1 = WorldFrameKey::back_gore_key(&pool);
        assert_ne!(k0, k1, "drip motion must invalidate the cached range");
        // The frame advance changes it.
        pool.slot_mut(0).frame.current_row = 4;
        assert_ne!(k1, WorldFrameKey::back_gore_key(&pool));
        // The fall frames (7..=9) leave the behind pass — back to 0.
        pool.slot_mut(0).frame.current_row = 8;
        assert_eq!(WorldFrameKey::back_gore_key(&pool), 0, "fall frames draw in front");
    }

    /// W4-d127 re-verify — the `wof_key` bit-pack (`frame/draw.rs`'s
    /// `WorldFrameKey.wof_key`, `Main.DrawWoF`'s draw inputs) is injective
    /// over the reachable band range. The four fields occupy disjoint bit
    /// ranges: clock [0,8), band top [8,24), band bottom [24,40), tongue
    /// [40,41). While a wall lives the bands are always valid (the first
    /// `style27_step` initialises them before any draw; the clamps hold them
    /// in `[underworld+10, +80]*16`, max `2400*16 = 38400 < 2^16`), so the
    /// sign-extended `as i64 as u64` shift never sees a negative and the
    /// fields never overlap. This pins the pack's layout: two states that
    /// differ in ANY one field produce different keys, and the max band
    /// value still fits its 16-bit field without spilling into the tongue.
    #[test]
    fn wof_key_field_layout_is_injective_over_the_band_range() {
        // The production packer from frame/draw.rs (the wall-present branch).
        let pack = crate::app::frame::draw::pack_wof_key;
        // The largest reachable band pixel value (Large world 2400 rows).
        let max_band = 2400 * 16; // 38400 < 65536 = 2^16
        assert!(max_band < (1 << 16), "the band fits its 16-bit field");
        // Each field alone changes the key (disjoint ranges).
        let base = pack(0, 1000, 2000, false);
        assert_ne!(base, pack(1, 1000, 2000, false), "the clock rides bits [0,8)");
        assert_ne!(base, pack(0, 1001, 2000, false), "the top rides bits [8,24)");
        assert_ne!(base, pack(0, 1000, 2001, false), "the bottom rides bits [24,40)");
        assert_ne!(base, pack(0, 1000, 2000, true), "the tongue rides bit 40");
        // The max band value does not spill into the tongue bit.
        let hi = pack(17, max_band, max_band, false);
        assert_eq!(hi >> 40, 0, "no band bit reaches the tongue field");
        // The clock wraps at 18 (the mouth clock's range), never reaching
        // the band top's bit 8.
        assert!(pack(17, 0, 0, false) < (1 << 8), "the clock stays below bit 8");
        // A full-range sweep: distinct (top, bottom) pairs stay distinct.
        let mut seen = std::collections::HashSet::new();
        for top in [0, 160, 1600, 16000, max_band] {
            for bottom in [0, 160, 1600, 16000, max_band] {
                assert!(seen.insert(pack(0, top, bottom, false)), "({top},{bottom}) aliases");
            }
        }
    }

    /// W4-d70 key-coverage witness: the Moon Lord parts' `GetMoonLordColoring`
    /// tint (`Main.cs:26325`, `Color.Lerp(White, (183,255,255), strength)`)
    /// rides the cached world range, so two frames that differ only in
    /// `LatestFilterStrength` must not share a cached range. The key input is
    /// the strength's bits, gated on a Moon Lord part being present (zero
    /// otherwise — Moon-Lord-free worlds keep the pre-wiring cache behaviour).
    #[test]
    fn moon_lord_strength_changes_the_frame_key() {
        let key = crate::app::frame::draw::moon_lord_strength_key;
        assert_ne!(key(true, 1.0), key(true, 0.5), "a changed strength must change the key");
        assert_eq!(key(true, 1.0), key(true, 1.0), "an unchanged strength must not");
        assert_eq!(key(false, 1.0), 0, "a Moon Lord part must be present");
        assert!(
            crate::app::frame::draw::is_moon_lord_kind(crate::npc::NpcKind::MoonLordCore),
            "the Moon Lord part gate covers the core"
        );
    }
}

/// `TR_POSE=sit|sleep` — writes the furniture beside the world spawn and
/// snaps the player on through the real interaction decode, so the
/// screenshots/tests exercise the live sitting/sleeping pose (the sim's
/// re-validation holds it; nothing wakes in a headless capture).
fn apply_pose_pin(world: &mut World, mut p: Option<&mut crate::player::Player>, mode: &str) {
    let put = |world: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16| {
        let i = world.index(x, y);
        world.tiles[i] = tr_core::tile::Tile {
            kind,
            frame_x: fx,
            frame_y: fy,
            ..Default::default()
        };
        world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
    };
    // `Player::spawn` seeds the header's spawn row and the fixed step drops
    // the feet onto the surface below. The pin builds its own stage — a flat
    // dirt ledge eight tiles right of the spawn with three air rows over it
    // — so the furniture/snap scene never fights the terrain (trees, bushes
    // and slopes would otherwise draw over or block the pose).
    let sx = world.spawn_x + 8;
    let mut ground = world.spawn_y;
    for _ in 0..400 {
        if world
            .tile(sx, ground)
            .is_some_and(|t| t.active() && td::TILE_SOLID.has(t.kind))
        {
            break;
        }
        ground += 1;
    }
    let sy = ground;
    for col in sx - 1..=sx + 4 {
        put(world, col, sy, 1, 0, 0); // the dirt floor
        for y in (sy - 3)..sy {
            let i = world.index(col, y);
            world.tiles[i] = tr_core::tile::Tile::default(); // the clearance
        }
    }
    match mode {
        // The left-facing chair (15): the top cell carries `frameY = 0`, the
        // bottom `frameY = 18` (the 40-px style stride's second row).
        "sit" => {
            put(world, sx, sy - 2, 15, 0, 0);
            put(world, sx, sy - 1, 15, 0, 18);
            if let Some((seat_x, seat_y, dir, off)) =
                edit::sitting_target_info(world, sx, sy - 1, 1)
            {
                if let Some(p) = p.as_deref_mut() {
                    p.sit_down(world, seat_x, seat_y, dir, off);
                }
            }
        }
        // The unflipped style-0 bed (79): columns `frameX 0/18/36/54`, the
        // bottom row `frameY = 18` (the 36-px style stride).
        "sleep" => {
            for (dx, fx) in [0i16, 18, 36, 54].iter().enumerate() {
                put(world, sx + dx as i32, sy - 2, 79, *fx, 0);
                put(world, sx + dx as i32, sy - 1, 79, *fx, 18);
            }
            if let Some((ax, ay, dir, style)) = edit::sleeping_target_info(world, sx, sy - 1) {
                if let Some(p) = p.as_deref_mut() {
                    p.sleep_down(world, ax, ay, dir, style);
                }
            }
        }
        _ => {}
    }
    // The pin writes tiles after the render chunks were built — the
    // revision bump is what `apply_edit` uses to rebuild them.
    world.revision = world.revision.wrapping_add(1);
}

/// The gen-time starter ledger's name resolution — `NPC.getNewNPCName`
/// (`NPC.cs:7281-7325`): the kind's `RandomFromCategory(<Kind>Names,
/// genRand)` pick, the raw draw word carried by the ledger record
/// (`worldgen::starter_npcs`). The category size resolves the index exactly
/// like `LanguageManager.RandomFromCategory` (`value[random.Next(Count)]`).
/// Kinds with no category (the C#'s `_ => ""` arm) keep the static name.
fn starter_npc_name(net_id: u16, roll: u32, name_variation: i32) -> String {
    // `VariantNPCProfile.GetNameForVariant` (`Profiles.cs:219-222`): the pet
    // variant profiles (bunny 656) name from the rolled
    // `BunnyNames_<variant>` category; the ledger carries the rolled index.
    let variant = if net_id == 656 && name_variation >= 0 {
        crate::town_arrival_pets::name_category_for(net_id as i32, name_variation)
    } else {
        None
    };
    let category = match variant.as_deref() {
        Some(category) => category,
        None => match net_id {
        17 => "MerchantNames",
        18 => "NurseNames",
        19 => "ArmsDealerNames",
        20 => "DryadNames",
        22 => "GuideNames",
        38 => "DemolitionistNames",
        54 => "ClothierNames",
        107 => "GoblinTinkererNames",
        108 => "WizardNames",
        124 => "MechanicNames",
        160 => "TruffleNames",
        178 => "SteampunkerNames",
        207 => "DyeTraderNames",
        208 => "PartyGirlNames",
        209 => "CyborgNames",
        227 => "PainterNames",
        228 => "WitchDoctorNames",
        229 => "PirateNames",
        353 => "StylistNames",
        368 => "TravelingMerchantNames",
        369 => "AnglerNames",
        453 => "SkeletonMerchantNames",
        441 => "TaxCollectorNames",
        550 => "BartenderNames",
        588 => "GolferNames",
        633 => "BestiaryGirlNames",
        663 => "PrincessNames",
        637 => "CatNames_Siamese",
        638 => "DogNames_Labrador",
        656 => "BunnyNames_White",
        670 => "SlimeNames_Blue",
        678 => "SlimeNames_Green",
        679 => "SlimeNames_Old",
        680 => "SlimeNames_Purple",
        681 => "SlimeNames_Rainbow",
        682 => "SlimeNames_Red",
        683 => "SlimeNames_Yellow",
        684 => "SlimeNames_Copper",
        _ => return String::new(),
        },
    };
    let size = crate::lang::category_size(category);
    if size == 0 {
        return String::new();
    }
    // `LanguageManager.cs:419` + `UnifiedRandom.cs:134-141`:
    // `Next(count) = (int)(Sample() * count)` where
    // `Sample() = InternalSample * 4.656612875245797E-10`, i.e.
    // `floor(raw / 2147483647 * count)` — NOT `raw % count` (A7-18).
    let idx = ((roll as f64 / 2147483647.0) * size as f64) as usize;
    crate::lang::random_from_category(category, idx.min(size - 1))
}

/// One `Player.inventory` record from the `.plr` (`Player.cs:56065-56089`):
/// `(type, stack, prefix)`. C# air is only the out-of-range
/// `num7 >= ItemID.Count` branch (`:56070-56079`, `netDefaults(0)`); every
/// other id runs `Item.netDefaults(num7)` (`Item.cs:1206-1362`), whose
/// negative switch maps the legacy band -1..-48 to real items (-1 -> 3521),
/// then stores the raw `stack = fileIO.ReadInt32()` (`:56082-56083`, no stack
/// check — `Item.IsAir` still reports `type > 0 && stack <= 0` as air at read
/// sites, `Item.cs:379-389`, but the type/prefix/favorite stay on the slot)
/// and runs `Item.Prefix(fileIO.ReadByte())` (`:56084`): a non-prefixable
/// kind (Wood 9) keeps prefix 0 (`Item.cs:505-512`), a prefixable kind keeps
/// a byte that `TryGetPrefixStatMultipliersForItem` accepts (`:558`; the
/// `.plr` reader already re-rolled rejected bytes on the load stream,
/// `player_file::checked_prefix`). The port's `ItemSlot.count` is a `u32`, so
/// a negative stack clamps to 0 — a deliberate deviation recorded in
/// `docs/ANALYSIS.md`; `stack == 0` keeps the type/prefix as in C#. The
/// port's `App.inventory` is the 10x5 grid, so only the file's first 50
/// records land here (coins/ammo live in `inv::EquipSlots`).
fn plr_inventory_slot(kind: i32, stack: i32, prefix: u8) -> ItemSlot {
    if kind >= 6196 {
        return EMPTY_SLOT; // `ItemID.Count` (:56070-56072, `netDefaults(0)`)
    }
    let kind = if kind < 0 {
        match crate::player_file::net_defaults_id(kind) {
            Some(real) => real as u16,
            None => return EMPTY_SLOT, // netDefaults no-op: fresh `new Item()` is air
        }
    } else {
        kind as u16
    };
    if kind == 0 {
        // type 0 still takes the else arm: the stack lands on the slot
        // (`:56082-56083`); `Item.Prefix` leaves 0 (not prefixable).
        return ItemSlot {
            kind: 0,
            name: "",
            count: stack.max(0) as u32,
            prefix: 0,
        };
    }
    ItemSlot {
        kind,
        name: registry::name(kind),
        count: stack.max(0) as u32,
        prefix: crate::prefix::explicit_prefix_without_reroll(kind, u16::from(prefix)),
    }
}

/// `Player.Deserialize`'s loadout block (`Player.cs:56444-56452`):
/// `CurrentLoadoutIndex = Utils.Clamp(fileIO.ReadInt32(), 0, Loadouts.Length - 1)`
/// then each `Loadouts[i].Deserialize` (`EquipmentLoadout.cs:47-61`). The read
/// `.plr` is the stored-sets owner (`saveglue.rs:990-1009` writes the live
/// sets back), so the played character's three sets and index land on the live
/// Player at character load and again in the f44 re-apply. Each slot's
/// `favorited` bool rebuilds the 30-bit share word (`armor[0..20]` bits 0..20,
/// `dye[0..10]` bits 20..30, `EquipmentLoadout.cs:31-45`).
fn apply_file_loadouts(p: &mut crate::player::Player, file: &crate::player_file::PlayerFile) {
    p.current_loadout_index = file.current_loadout.clamp(0, 2) as usize;
    p.loadouts = std::array::from_fn(|i| {
        let l = &file.loadouts[i];
        let mut out = crate::loadout::EquipmentLoadout::default();
        for (j, &(kind, stack, prefix, fav)) in l.armor.iter().enumerate() {
            out.armor[j] = plr_inventory_slot(kind, stack, prefix);
            out.set_shared(j, fav);
        }
        for (j, &(kind, stack, prefix, fav)) in l.dye.iter().enumerate() {
            out.dye[j] = plr_inventory_slot(kind, stack, prefix);
            out.set_shared(20 + j, fav);
        }
        out.hide = l.hide;
        out
    });
}

/// A09-0002 — `Player.Deserialize`'s four bank blocks (`Player.cs:56175-56224`):
/// bank/bank2/bank3 (`type stack prefix` x 40) and bank4 (`type stack prefix
/// favorited` x 40) land in `Player.banks[0..4]`, and the bank4 favorite bits
/// in `vault_favorites`. Without it `App::new` kept the live empty banks and
/// the next save overwrote the stored bank items with air.
fn apply_file_banks(p: &mut crate::player::Player, file: &crate::player_file::PlayerFile) {
    for (b, rows) in [&file.bank, &file.bank2, &file.bank3].into_iter().enumerate() {
        for (i, &(kind, stack, prefix)) in rows.iter().enumerate() {
            p.banks[b][i] = plr_inventory_slot(kind, stack, prefix);
        }
    }
    for (i, &(kind, stack, prefix, favorited)) in file.bank4.iter().enumerate() {
        p.banks[3][i] = plr_inventory_slot(kind, stack, prefix);
        p.vault_favorites[i] = favorited;
    }
}

/// W4-g88 — the sidecar's permanent life/mana cap pair (`Player.Deserialize`'s
/// `statLifeMax` / `statManaMax` read, `Player.cs:55943-55954`): the life pair
/// (`:55943-55948`) and the mana pair (`:55950-55954`). `App::new` applies it
/// BEFORE the hp clamp (`p.hp = saved.hp.clamp(...)`) so a saved 405-life
/// character keeps its 405 hp. Shared with the `crystals.rs` round-trip
/// witness so the test pins this live apply order instead of a copy (p02510).
pub(crate) fn apply_saved_permanent_maxima(
    p: &mut crate::player::Player,
    saved: &persist::SavedPlayer,
) {
    if let Some((base, effective)) = saved.life_max {
        // c2290 — the effective half is raw file data (never validated by
        // persist.rs); floor both at 1 so the hp clamp can never see
        // min > max on a corrupt sidecar.
        p.life_max_base = base.max(1);
        p.max_hp = effective.max(1);
    }
    if let Some((base, effective)) = saved.mana_max {
        p.mana_max_base = base;
        p.mana_max = effective;
    }
}

/// `NewCraftingUI.Visible`'s boot state (`NewCraftingUI.cs:240`): false — the
/// panel opens only through the closed grid toggle (`CraftingUI.cs:295-315` →
/// `NewCraftingUI.cs:918-928`), a station filter (`Player.cs:33611-33615`) or
/// the guide menu (`Main.cs:41107`); `Player.OpenInventory` (`Player.cs:5074-5084`)
/// does not open it (`a02-032`). `TR_CRAFT=1` forces it open for fixtures,
/// `TR_NOCRAFT=1` masks it; an open chest closes it (`OpenChest` →
/// `NewCraftingUI.Close`, `chest.rs:408`).
fn boot_crafting_open(chest_open: bool, craft_override: bool, no_craft: bool) -> bool {
    !chest_open && craft_override && !no_craft
}

/// `Player.cs:56003-56007`'s `ReadRGB()` colour into the live `[u8; 4]`
/// fields (XNA `Color` alpha 255).
fn rgba_from_rgb(rgb: [u8; 3]) -> [u8; 4] {
    [rgb[0], rgb[1], rgb[2], 255]
}

/// `Main.ItemIconCacheVerification`'s decay predicate (`Main.cs:47761-47779`):
/// any non-zero pointer move decrements the linger, a >4 px move (the float
/// `Vector2.Distance`, `:47765`) or a selected-item switch zeroes it. One
/// shared copy for the live draw pass (`frame/draw.rs`) and
/// [`App::item_icon_cache_verification`] so the tests exercise the same code.
pub(crate) fn item_icon_cache_verify(
    time: &mut i32,
    pos: Vec2,
    kind: u16,
    pointer: Vec2,
    selected_kind: u16,
) {
    if *time > 0 {
        let d = (pos - pointer).length();
        if d != 0.0 {
            *time -= 1;
        }
        if d > 4.0 {
            *time = 0;
        }
        if kind != selected_kind {
            *time = 0;
        }
    }
}

impl App {
    /// The swapchain size in pixels (the deterministic fallback mirrors the
    /// `TR_SHOT`/headless default of 1280x720).
    pub(crate) fn screen_size(&self) -> (f32, f32) {
        world_sim::camera::screen_size(self)
    }

    /// The per-call inputs `Dust.NewDust` reads off `Main` (`Dust.cs:77-98`),
    /// S1-E-1 phase 2: `gameMenu` is the front state (`menu.is_some() ||
    /// front.is_some()`, the mod.rs:1054 gate), `gamePaused` is S1-B-3's
    /// field, sync loads never generate (`isGeneratingOrLoadingWorld` only
    /// covers the async loader), `screenPosition` is the UNSCALED view origin
    /// (`camera - screen*0.5`, zoom is not applied — `Main.cs:64278-64281`)
    /// and `screenWidth/Height` the UI size the C# cull rect uses verbatim
    /// (`Dust.cs:97-101`).
    pub(crate) fn spawn_ctx(&self) -> tr_core::particles::SpawnCtx {
        let (sw, sh) = self.screen_size();
        spawn_ctx_from(
            self.menu.is_some() || self.front.is_some(),
            self.game_paused,
            self.camera,
            Vec2::new(sw, sh),
            self.zoom,
            self.gfx_quality.max_dust_to_draw,
        )
    }

    /// `Main.ItemIconCacheUpdate` (`Main.cs:47754-47759`): the tool-icon
    /// linger re-arm — the pointer in the update-time `SetZoom_MouseInWorld`
    /// basis (screen-centred, `RenderZoom`-divided and `(int)`-truncated,
    /// `PlayerInput.cs:2570-2575`), the selected kind, 10 frames.
    /// S1-W4-g81 residuals.
    pub(crate) fn item_icon_cache_update(&mut self, kind: u16) {
        let (sw, sh) = self.screen_size();
        let screen = Vec2::new(sw, sh);
        let half = screen * 0.5;
        // A09-0057 — runs in the update pass: `SetZoom_MouseInWorld` reads
        // the LAST draw's `GameViewMatrix.RenderZoom` (`Main.cs:63704`,
        // `PlayerInput.cs:2570`), not this tick's just-changed zoom.
        // A09-0234 — the transform's input is the int `Main.mouseX/Y`
        // (`PlayerInput.cs:938`, `:2572`; `Main.cs:47756` `MouseScreen` is
        // int-valued), so the fractional winit pointer truncates first, as in
        // `mouse_world_with_zoom`.
        let mp = Vec2::new((self.mouse_pos.x as i32) as f32, (self.mouse_pos.y as i32) as f32);
        let p = half + (mp - half) / self.update_render_zoom(screen);
        self.item_icon_cache_pos = Vec2::new((p.x as i32) as f32, (p.y as i32) as f32);
        self.item_icon_cache_kind = kind;
        self.item_icon_cache_time = 10;
    }

    /// `Main.ItemIconCacheVerification` (`Main.cs:47761-47779`) runs in the
    /// draw pass (`app/frame/draw.rs`, after the layer-40 icon draw — the
    /// C#'s call site `Main.cs:46226`) through the shared
    /// [`item_icon_cache_verify`]: the field destructure there holds
    /// `renderer`, so a whole-`self` method would conflict. Vanilla stores
    /// the zoomed `MouseScreen` during the world update and compares it
    /// under `SetZoom_UI` (`:47765`); the port
    /// converts the store through the same `SetZoom_MouseInWorld` transform
    /// (`PlayerInput.cs:2570-2575`) and compares against
    /// [`Self::hud_pointer`] (the `SetZoom_Scaled`/logical pointer) here and
    /// the `ui_mouse` in the draw, so the `Main.UIScale` factor is applied
    /// exactly as vanilla (a13-mod-03-3).
    /// While the linger runs, a non-zero mouse move decrements it, a >4 px
    /// move zeroes it, and a selected-item switch zeroes it. S1-W4-g81.
    pub(crate) fn item_icon_cache_verification(&mut self) {
        // The same shared `item_icon_cache_verify` the draw pass calls, with
        // the logical pointer (`Main.cs:47765` reads `MouseScreen` under
        // `SetZoom_UI`, not the raw winit position).
        let mut time = self.item_icon_cache_time;
        item_icon_cache_verify(
            &mut time,
            self.item_icon_cache_pos,
            self.item_icon_cache_kind,
            self.hud_pointer(),
            self.inventory[self.selected].kind,
        );
        self.item_icon_cache_time = time;
    }

    /// `Main.mH` (`Main.cs:46998-47026`): 256 while the minimap HUD is live,
    /// clamped by the 600 px equipment push-up — the same value `frame()`
    /// hands the inventory draw, so the HUD hit tests and the draw agree.
    pub(crate) fn main_m_h(&self) -> f32 {
        let minimap_live = self.settings.map_enabled
            && self.map.as_ref().is_some_and(|m| !m.open)
            && self.map_style == 1;
        // `Main.cs:46998-47026`: `mH` clamps against `Main.screenHeight`,
        // which `PlayerInput.SetZoom_UI` leaves at `original / Main.UIScale`
        // while the interface is live. Read the same logical height the
        // draw passes to `draw_hud`, or the equip pages/icons and their hit
        // tests disagree at UIScale != 1 (review e1 P1-b).
        // `RecommendedEquipmentAreaPushUp` is 610 while a Demon Heart /
        // master-mode accessory row can show (`Main.cs:3179-3188`). K10-22.
        let extra_row = crate::ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()).count() > 0;
        crate::ui::minimap::main_m_h_with_map_enabled(
            self.settings.map_enabled,
            minimap_live,
            self.hud_screen_size().1,
            extra_row,
        )
    }

    /// `Main.UIScale` for the in-world HUD/interface space (`PlayerInput.
    /// SetZoom_UI`, `:2502-2505`): 1.0 on the front screens and the
    /// fullscreen map (a separate physical run), the applied scale otherwise.
    pub(crate) fn hud_ui_scale(&self) -> f32 {
        if self.menu.is_some() || self.front.is_some() {
            return 1.0;
        }
        if self.map.as_ref().is_some_and(|m| m.open) {
            return 1.0;
        }
        let (sw, sh) = self.screen_size();
        self.settings.applied_ui_scale(sw, sh)
    }

    /// `PlayerInput.SetZoom_Scaled` (`PlayerInput.cs:2579-2586`): scale the
    /// original screen by the f32 reciprocal of `Main.UIScale` and truncate —
    /// `1920x1080` at `UIScale 1.2` gives `1600x900`, while a direct division
    /// rounds to `1599x899`.
    pub(crate) fn hud_scaled_screen(sw: f32, sh: f32, s: f32) -> (f32, f32) {
        let inv = 1.0 / s;
        ((sw * inv) as i32 as f32, (sh * inv) as i32 as f32)
    }

    /// The logical (`screen * (1 / Main.UIScale)`) HUD screen — the space every
    /// in-world HUD hit test and the scaled UI draw use. `SetZoom_Scaled`
    /// assigns `Main.screenWidth/Height` through an `(int)` cast
    /// (`PlayerInput.cs:2539`, `:2581-2586`), so the port truncates exactly
    /// the same way (a13-mod-03-2).
    pub(crate) fn hud_screen_size(&self) -> (f32, f32) {
        let (sw, sh) = self.screen_size();
        Self::hud_scaled_screen(sw, sh, self.hud_ui_scale())
    }

    /// The logical HUD pointer (`PlayerInput.SetZoom_Scaled`, `:2581-2586`):
    /// `Main.UIScale` for the interface, the raw pointer for the world.
    pub(crate) fn hud_pointer(&self) -> Vec2 {
        if crate::env::mouse_pin().is_some() {
            self.mouse_pos
        } else {
            hud_scaled_pointer(self.mouse_pos, self.hud_ui_scale())
        }
    }

    /// `ChildSafety.Disabled = GoreVisualsAllowed` — the settings load/store
    /// pair (`Main.cs:4373`, `:4606`) and the toggle (`:51423`). The blood
    /// toggle ON is the vanilla default (the gate skipped); OFF arms the
    /// spawn-side re-type (`ChildSafety.DangerousGore`,
    /// `GameContent/ChildSafety.cs:17-20`). The menu owns the live copy
    /// while it is open, so `menu_blood` carries that copy's flag and `None`
    /// falls back to the stored settings; run once per frame from `frame()`.
    pub(crate) fn sync_child_safety(&mut self, menu_blood: Option<bool>) {
        let disabled = menu_blood.unwrap_or(self.settings.blood);
        self.dust.child_safety.disabled = disabled;
        // `ChildSafety.Disabled` is one static in the C# (`GameContent/ChildSafety.cs:15`),
        // so the gore spawn gate reads the same flag.
        self.gore.child_safety.disabled = disabled;
    }

    /// `Main.DrawPageIcons`' tail (`Main.cs:43996-44000`): `EquipPage` is the
    /// page the held item forces (`ItemSlot.SelectEquipPage`,
    /// `ItemSlot.cs:4657-4687`), falling back to `Main.EquipPageSelected`. Run
    /// once per frame from `frame()` so the auto-jump is undone as soon as the
    /// cursor stack empties.
    ///
    /// `DrawInterface_27_Inventory`'s closed arm (`Main.cs:46892-46893`): with
    /// the inventory closed `EquipPage = 0` and `DrawInventory` (so
    /// `DrawPageIcons`' tail) does not run; `EquipPageSelected` persists.
    pub(crate) fn resolve_equip_page(&mut self) {
        if !self.inventory_open {
            self.equip_page = 0;
            return;
        }
        let forced = crate::ui::chrome::select_equip_page(
            self.mouse_item.kind,
            self.mouse_item.count,
            self.equip_page_selected,
        );
        self.equip_page = if forced == -1 {
            self.equip_page_selected
        } else {
            forced
        };
    }

    pub(crate) fn update_player(&mut self, dt: f32) {
        world_sim::player::update_player(self, dt);
    }

    /// `Player.TrySwitchingLoadout` (`Player.cs:5658-5679`) over the live App
    /// state: the swap core runs on `Player` + `App.equip`, then the local
    /// tails fire — `Main.mouseLeftRelease = false` (`:5668`),
    /// `ItemSlot.RecordLoadoutChange` (`:5669`), `SoundEngine.PlaySound(12)`
    /// (`:5670`) and `NetMessage.TrySendData(147)` (`:5671`, the
    /// `send_sync_loadout` MP push). `UsingOrReusingItem` (`:4055-4065`) is
    /// summarised from the port's swing/reuse/channel timers (`App.swing` =
    /// itemAnimation > 0, `App.reuse_delay` = reuseDelay > 0, `Player.channel`)
    /// plus the `pendingItemReuse` latch (`App.pending_item_reuse`, `:4061` —
    /// the fourth member, armed at the animation-zero tick of a held
    /// non-autoReuse swing, `world_sim/editing.rs`). The `clientCloneLoadouts`
    /// (`:5670`) and `LoadoutChange` particle (`:5672-5676`) tails run below
    /// (the clone snapshot and the synchronous orchestra spawn at `Center`).
    pub(crate) fn try_switching_loadout(&mut self, index: usize) -> bool {
        let using_or_reusing = self.swing > 0.0
            || self.reuse_delay > 0.0
            || self.pending_item_reuse
            || self.player.as_ref().is_some_and(|p| p.channel);
        let ok = match self.player.as_mut() {
            Some(p) => p.try_switching_loadout(
                index,
                &mut self.equip.armor,
                &mut self.equip.dye,
                &mut self.equip_share_flags,
                using_or_reusing,
            ),
            None => false,
        };
        if ok {
            // `clientCloneLoadouts(Main.clientPlayer)` (`:5667`): the swapped
            // sets clone into the `5`-diff baseline so the next
            // `TrySyncingMyPlayer` array diff sees them as already-synced.
            // A09-0317: the snapshot is `net_clone_items` (the live `5` diff
            // baseline), not a dead side-copy.
            self.reclone_loadout_items();
            self.ui_left_press = false; // `Main.mouseLeftRelease = false` (`:5668`)
            // `RecordLoadoutChange` (`:5669`): stamp the visual tick clock
            // `Main.timeForVisualEffects` (`ItemSlot.cs:2800-2803`), not
            // `anim_time * 60` (seconds ≠ ticks under focus-pause / fps ≠ 60).
            self.loadout_change_time = (self.time_for_visuals % 216000.0) as f32;
            self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:5670`)
            // `NetMessage.TrySendData(147, -1, -1, null, whoAmI, loadoutIndex)`
            // (`:5671`): the MP push (no-op while `NetRole::Off`).
            self.send_sync_loadout(index);
            // `ParticleOrchestrator.RequestParticleSpawn(clientOnly: false,
            // ParticleOrchestraType.LoadoutChange, { PositionInWorld = Center,
            // UniqueInfoPiece = loadoutIndex }, whoAmI)` (`:5672-5676`): the
            // direct router spawn on `Main.rand` (single-player arm).
            if let Some(p) = self.player.as_ref() {
                let (cx, cy) = p.center();
                let settings = crate::orchestrator_dust::OrchestraSettings {
                    position: Vec2::new(cx, cy),
                    movement: Vec2::ZERO,
                    info: index as i32,
                    // A09-0235 — `Main.player[whoAmI]` is the local player; the
                    // `players` slice below holds only `self.player` at index 0
                    // (`D54Players` contract), so the invoker is 0, not the
                    // net slot `local_id`.
                    invoker: 0,
                };
                let ctx = self.spawn_ctx();
                let disco = self.disco;
                let players = [self.player.as_ref()];
                crate::orchestrator_dust::spawn_orchestra(
                    crate::orch_dispatch::d54_kind::LOADOUT_CHANGE,
                    &settings,
                    self.rngs.global(),
                    disco,
                    &mut self.dust,
                    &mut self.gore,
                    &ctx,
                    &self.world,
                    &players[..],
                    self.settings.flashy_effects_world,
                    self.scene_state.shimmer_alpha,
                    Some(&mut self.audio),
                );
                // A09-0208 — the same request's network tail
                // (`ParticleOrchestrator.cs:60-63`): `clientOnly: false` sends
                // `NetParticlesModule` with the override invoker `whoAmI`
                // (`Player.cs:5672-5676`) = the local slot on the wire.
                let wire = crate::orchestrator_dust::OrchestraSettings {
                    invoker: self.local_id as u8,
                    ..settings
                };
                self.net_send_particle(
                    crate::orch_dispatch::d54_kind::LOADOUT_CHANGE,
                    &wire,
                );
            }
        }
        ok
    }

    /// `ItemSlot.ToggleLoadoutShare` (`ItemSlot.cs:851-861`): flip the equip
    /// slot's share flag (`Item.favorited` in the `canLoadoutShareAt` contexts)
    /// + `PlaySound(12)`; turning it ON clears the same slot's share in every
    /// stored loadout (`ClearSlotShareInOtherLoadouts`, `ItemSlot.cs:863-884`). `context`
    /// 8/9/10/11 index `Player.armor`, 12 `Player.dye`; `idx` is the array
    /// index. Returns `true` when the toggle ran (the caller plays the cue).
    pub(crate) fn toggle_loadout_share(&mut self, context: i32, idx: usize) -> bool {
        if !crate::ui::loadout::can_loadout_share_at(context) {
            return false;
        }
        let is_dye = context == 12;
        let cap = if is_dye { crate::inv::DYE } else { crate::inv::ARMOR };
        if idx >= cap {
            return false;
        }
        let bit = if is_dye { crate::inv::ARMOR + idx } else { idx };
        let now_on = self.equip_share_flags & (1 << bit) == 0;
        if now_on {
            self.equip_share_flags |= 1 << bit;
            // `Player.Settings.DisableLoadoutShareHint` (`ItemSlot.cs:858` →
            // `Player.cs:390-397`): the turn-ON arm clears the hint flag and
            // re-saves the config (only when it was still true).
            if self.settings.show_loadout_share_hint {
                self.settings.show_loadout_share_hint = false;
                let _ = self.settings.save();
            }
            // `ClearSlotShareInOtherLoadouts` (`ItemSlot.cs:863-884`): the stored sets'
            // same-slot share clears (the live set is not in `Loadouts`).
            if let Some(p) = self.player.as_mut() {
                for loadout in p.loadouts.iter_mut() {
                    loadout.set_shared(bit, false);
                }
            }
        } else {
            self.equip_share_flags &= !(1 << bit);
        }
        self.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`:855`)
        true
    }

    /// The equip slot's live share flag (`Item.favorited` in the
    /// `canLoadoutShareAt` contexts) — the draw's shared-item overlay reads it.
    pub(crate) fn equip_slot_shared(&self, context: i32, idx: usize) -> bool {
        let bit = if context == 12 { crate::inv::ARMOR + idx } else { idx };
        bit < 30 && self.equip_share_flags & (1 << bit) != 0
    }

    /// `Main.mouseNPC`'s per-frame lifecycle
    /// (`DrawInterface_38_MouseCarriedObject`, `Main.cs:46347-46378` +
    /// `DrawInterface_27_Inventory`'s closed-inventory clear, `:46892-46893`):
    /// a carried item drops the head (`:46350-46352`), a closed inventory
    /// drops it (`:46892`), and a carried NPC that died or changed type
    /// downgrades to the housing query (`:46374-46377`). Runs once per
    /// frame beside `resolve_equip_page`; the click handler re-checks the
    /// item arm after its own pickups so the drop is same-frame.
    pub(crate) fn refresh_mouse_npc(&mut self) {
        // A09-0236 / `Main.cs:3167-3177` `MouseDisplayItem` + `:46349-46352`
        // `Item inv = MouseDisplayItem; if (!inv.IsAir) SetMouseNPC(-1, -1)`:
        // the carried stack is the fake cursor item over the mouse item.
        if self.mouse_item.count > 0 || self.fake_cursor.item_type() != 0 || !self.inventory_open {
            // `SetMouseNPC(-1, -1)` (`Main.cs:3388-3392`).
            self.mouse_npc_index = -1;
            self.mouse_npc_type = -1;
            return;
        }
        if self.mouse_npc_index >= 0 {
            let live = self
                .npcs
                .get(self.mouse_npc_index as usize)
                .is_some_and(|n| {
                    // `if (!nPC.active || nPC.type != mouseNPCType)`
                    // (`Main.cs:46374`); the port roster keeps dead NPCs with
                    // `hp == 0` (`NPC.active` is `hp > 0`).
                    n.hp > 0 && n.kind.net_id() == self.mouse_npc_type
                });
            if !live {
                // `SetMouseNPC_ToHousingQuery()` (`Main.cs:3394-3397`).
                self.mouse_npc_index = -1;
                self.mouse_npc_type = 0;
            }
        }
    }

    /// `Main.DoUpdate_F11_ToggleUI` (`Main.cs:18682-18704`): the F11
    /// screenshot-mode toggle. `releaseUI` is the press latch — the flip
    /// fires only while it stands, then drops until the key releases. The
    /// flip plays `SoundEngine.PlaySound(12)` (`:18696`). The C# runs the
    /// pass on every update (menus included, `:17431`); the port routes it
    /// through `world_key` (the in-world key arm) — the menu/front screens
    /// own their keys, and `hideUI` only gates the in-world interface.
    pub(crate) fn toggle_hide_ui(&mut self, f11_down: bool) {
        if f11_down {
            if self.release_ui {
                self.hide_ui = !self.hide_ui;
                self.audio.play_menu("Menu_Tick");
            }
            self.release_ui = false;
        } else {
            self.release_ui = true;
        }
    }

    /// `Player.cs:24950-24971`: the fullscreen-map controls. The pan
    /// step is `16 / scale` tiles **once per frame, with no `dt` factor** (the
    /// original runs it in the per-frame input pass); each movement arm also
    /// cancels the pylon pan target (`PanTargetMapFullscreen = false`).
    pub(crate) fn update_map_input(&mut self) {
        let mouse = self.mouse_held();
        let Some(m) = self.map.as_mut() else { return };
        let step = 16.0 / m.scale;
        let binds = &self.keybinds;
        let map_binds = &self.map_binds;
        let keys = &self.keys;
        // The pan rows are the movement binds (`Main.cUp`..`Main.cRight`,
        // `Main.cs:2161-2167`) and nothing else: the C# has no arrow-key
        // pan (`Player.cs:24950-24971`).
        let held = |action: crate::input_map::Action| {
            crate::input_map::is_bound_hold(binds, action, keys.iter(), mouse)
        };
        // `Player.cs:24950-24971`: each held movement row pans the map AND
        // cancels an armed pylon pan target (`PanTargetMapFullscreen =
        // false` in every arm, `:24954`/`:24959`/`:24964`/`:24969` — the
        // shared gap both overlay siblings missed, W4-f46 close).
        if held(crate::input_map::Action::Up) {
            m.pan_target = None; // `:24954`
            m.pos[1] -= step;
        }
        if held(crate::input_map::Action::Down) {
            m.pan_target = None; // `:24959`
            m.pos[1] += step;
        }
        if held(crate::input_map::Action::Left) {
            m.pan_target = None; // `:24964`
            m.pos[0] -= step;
        }
        if held(crate::input_map::Action::Right) {
            m.pan_target = None; // `:24969`
            m.pos[0] += step;
        }
        // `Main.cs:2233-2235`: `cMapZoomIn = "Add"`, `cMapZoomOut =
        // "Subtract"` — the menuMode 272727 rows, not a fixed key. The hold
        // test sees mouse rebinds too (`Mouse1`-`Mouse5` joined onto the
        // keyboard scan, `PlayerInput.cs:1521`; c2220).
        if crate::input_map::bind_name_held(
            map_binds[crate::input_map::MapAction::ZoomIn.index()].as_str(),
            keys.iter(),
            mouse,
        ) {
            m.scale = map::map_key_scale(m.scale, true);
        }
        if crate::input_map::bind_name_held(
            map_binds[crate::input_map::MapAction::ZoomOut.index()].as_str(),
            keys.iter(),
            mouse,
        ) {
            m.scale = map::map_key_scale(m.scale, false);
        }
        // A09-0389 — the drag and the clamp are the `DrawMap` half
        // (`Main.cs:56847-56866`/`:56894-56920`), outside the input gate.
        self.update_map_drag();
    }

    /// `Main.cs:56847-56866` (left-button drag through `Main.grabMapX/Y`)
    /// and `:56894-56920` (the `mapFullscreenScale`/`mapFullscreenPos`
    /// clamp): the `DrawMap` half of the fullscreen map, which the C# runs
    /// every frame regardless of `Main.drawingPlayerChat` (A09-0389).
    /// `Main.cs:56849`: `Main.mouseLeft && !CaptureManager.Instance.UsingMap`
    /// — while the capture interface owns the map the whole drag block is
    /// skipped (`CaptureManager.cs:44-54`: false while inactive); the grab
    /// anchor is NOT touched, exactly like the C# leaving grabMapX/Y stale.
    /// A09-0237/A09-0238: `grabMapX`/`grabMapY` and `Main.mouseX/Y` are ints
    /// (`PlayerInput.cs:1426-1427` `(int)(MouseInfo.X * RawMouseScale.X)`),
    /// so the fractional winit pointer truncates before the anchor/delta.
    pub(crate) fn update_map_drag(&mut self) {
        let (sw, _) = self.screen_size();
        let Some(m) = self.map.as_mut() else { return };
        let cursor = Vec2::new(self.mouse_pos.x.trunc(), self.mouse_pos.y.trunc());
        if self.mine_down {
            if !self.capture.using_map() {
                if let Some(anchor) = self.map_grab {
                    let d =
                        map::map_drag_delta([cursor.x - anchor[0], cursor.y - anchor[1]], m.scale);
                    m.pos[0] += d[0];
                    m.pos[1] += d[1];
                }
                self.map_grab = Some([cursor.x, cursor.y]);
            }
        } else {
            self.map_grab = None;
        }
        m.scale = map::map_scale_clamp(sw, self.world.width, m.scale);
        m.pos = map::map_clamp_pos(m.pos, &self.world);
    }

    /// `Player.cs:25087-25126`: the not-fullscreen arm of the map-key input
    /// block — while `Main.mapStyle == 1`, held `MapZoomIn`/`MapZoomOut`
    /// (`Main.cMapZoomIn`/`cMapZoomOut`, defaults `Add`/`Subtract`,
    /// `Main.cs:2233-2235`) scale `Main.mapMinimapScale` by 1.025/0.975 per
    /// update (`ui::minimap::apply_key_zoom`) and `MapAlphaUp`/`MapAlphaDown`
    /// (`PageUp`/`PageDown`, `:2237-2239`) step `Main.mapMinimapAlpha`
    /// ±0.015 (`:25099-25106`); while `Main.mapStyle == 2` the same rows step
    /// `Main.mapOverlayScale` ×1.05/×0.95 + `Main.mapOverlayAlpha` ±0.015
    /// (`:25108-25126`). No `mapEnabled` gate — the C# arms check only the
    /// style (`:25089`/`:25108`); the draw side is what goes dark. As in the
    /// C# the tick leaves the minimap statics raw: the draw-side clamps
    /// (`Main.cs:57031-57046`) run only in `Main.DrawMap`
    /// (`WorldMap::clamp_minimap_axis`, called by the minimap draw path). The
    /// style-2 overlay keeps its tick-side state clamps (`:57068-57084`); its
    /// DRAW stays D18; the state rides for the keys
    /// (W4-g53 `a9774d2a` superset folded — research/84 §10 dup ruling).
    /// The Tab style-cycle row (`:25127-25143`) is `world_key`'s
    /// `MapAction::Style` arm (the port's press edge); the fullscreen half
    /// is `update_map_input` above.
    pub(crate) fn update_minimap_zoom_keys(&mut self) {
        // `Player.cs:24946`: the whole input block sits behind the
        // chat/sign/chest editors (`!drawingPlayerChat && !editSign &&
        // !editChest && !blockInput`). The port's chat overlay is the live
        // one; the two editors are the keyboard front states. `Main.blockInput`
        // has no port field (no blocking overlay), so that term folds out.
        if self.chat.open
            || self.chest_editing()
            || self.sign_editing()
            || self.menu.is_some()
            || self.front.is_some()
        {
            return;
        }
        if self.map_style != 1 && self.map_style != 2 {
            return;
        }
        if self.map.as_ref().is_some_and(|m| m.open) {
            return; // the fullscreen arm is `update_map_input`
        }
        let (sw, sh) = self.screen_size();
        let mouse = self.mouse_held();
        let map_binds = &self.map_binds;
        let keys = &self.keys;
        // `PlayerInput.cs:1516-1519`: while `WritingText` (a search bar owns
        // the keyboard) the pressed keyboard list is cleared before the
        // triggers are built — only the tracked mouse keys still scan.
        let key_limit = if self.text_input_active() { 0 } else { usize::MAX };
        let held = |action: crate::input_map::MapAction| {
            crate::input_map::bind_name_held(
                map_binds[action.index()].as_str(),
                keys.iter().take(key_limit),
                mouse,
            )
        };
        let zoom_in = held(crate::input_map::MapAction::ZoomIn);
        let zoom_out = held(crate::input_map::MapAction::ZoomOut);
        let alpha_up = held(crate::input_map::MapAction::AlphaUp);
        let alpha_down = held(crate::input_map::MapAction::AlphaDown);
        if self.map_style == 1 {
            if let Some(m) = self.map.as_mut() {
                // `Player.cs:25089-25107`: the tick ONLY multiplies/adds
                // (`Main.mapMinimapScale *= 1.025/0.975`, `mapMinimapAlpha
                // ±= 0.015`) — the 0.2..3 and 0.01..1 clamps with write-back
                // live only in `Main.DrawMap` (`Main.cs:57031-57046`), so they
                // belong to the minimap draw path (`WorldMap::clamp_minimap_axis`).
                ui::minimap::apply_key_zoom(zoom_in, zoom_out, &mut m.minimap_scale);
                if alpha_up {
                    m.minimap_alpha = map::map_key_alpha(m.minimap_alpha, true);
                }
                if alpha_down {
                    m.minimap_alpha = map::map_key_alpha(m.minimap_alpha, false);
                }
            }
        } else if let Some(m) = self.map.as_mut() {
            // `:24930-24947`: the overlay's rows — ×1.05/×0.95 (the same
            // pair as the fullscreen zoom) + ±0.015.
            if zoom_in {
                m.overlay_scale = map::map_key_scale(m.overlay_scale, true);
            }
            if zoom_out {
                m.overlay_scale = map::map_key_scale(m.overlay_scale, false);
            }
            if alpha_up {
                m.overlay_alpha = map::map_key_alpha(m.overlay_alpha, true);
            }
            if alpha_down {
                m.overlay_alpha = map::map_key_alpha(m.overlay_alpha, false);
            }
            // `Main.cs:57068-57084`: RenderZoom = ForcedMinimumZoom *
            // Clamp(GameZoomTarget, 1, 2) (`:63704`, the port's `zoom`), and
            // `GameViewMatrix.RenderZoom.X` is the 1/128-quantized
            // `ZoomMatrix.M11` (`SpriteViewMatrix.cs:98`, `:149-154`:
            // `Utils.Round(_zoom / (1/128)) * (1/128)`; c0231).
            let raw_zoom = Self::forced_minimum_zoom((sw, sh)) * self.zoom;
            let render_zoom =
                (raw_zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0);
            m.overlay_scale =
                map::overlay_scale_clamp(sw, self.world.width, render_zoom, m.overlay_scale);
            m.overlay_alpha = map::map_alpha_clamp(m.overlay_alpha);
        }
    }

    /// `Player.cs:25127-25143` — the NOT-fullscreen MapStyle trigger: the Tab
    /// press cycles `Main.mapStyle` 0→1→2→0 with sound 12 on the
    /// `releaseMapStyle` latch. The zoom/alpha rows above it (`:25087-25126`)
    /// are owned solely by [`Self::update_minimap_zoom_keys`] (one port, one
    /// run per tick); this function must not step them a second time. Runs
    /// while NOT fullscreen (the fullscreen arm lives in
    /// [`Self::update_map_input`]) and under the same `Player.cs:24946`
    /// chat/sign/chest input gate as the zoom/alpha rows; the C# block has
    /// NO `Main.mapEnabled` gate (`:25127-25143`), so the Tab cycle still
    /// runs with the map turned off.
    pub(crate) fn update_map_style_keys(&mut self) {
        if self.map.as_ref().is_some_and(|m| m.open) {
            return;
        }
        if self.chat.open
            || self.chest_editing()
            || self.sign_editing()
            || self.menu.is_some()
            || self.front.is_some()
        {
            return;
        }
        let mouse = self.mouse_held();
        let map_binds = &self.map_binds;
        let keys = &self.keys;
        // `PlayerInput.cs:1516-1519`: `WritingText` clears the pressed
        // keyboard list; the held Tab then reads false and the else arm
        // re-arms the release latch exactly like the C#.
        let key_limit = if self.text_input_active() { 0 } else { usize::MAX };
        let bound = |action: crate::input_map::MapAction| {
            crate::input_map::bind_name_held(
                map_binds[action.index()].as_str(),
                keys.iter().take(key_limit),
                mouse,
            )
        };
        // `Player.cs:25127-25143` — the style cycle rides `mapStyle != 0`
        // (the `if (this.mapStyle)` trigger, not the Main.mapStyle value):
        // the Tab press cycles 0→1→2→0 with sound 12, on the release latch.
        if bound(crate::input_map::MapAction::Style) {
            if self.release_map_style {
                self.audio.play_menu("Menu_Tick");
                self.map_style += 1;
                if self.map_style > 2 {
                    self.map_style = 0;
                }
            }
            self.release_map_style = false;
        } else {
            self.release_map_style = true;
        }
    }

    /// `Main.UpdateViewZoomKeys` (`Main.cs:17076-17090`): the `ViewZoomIn`/
    /// `ViewZoomOut` triggers adjust `GameZoomTarget` by 0.02 per update while
    /// held, clamped to 1.0..2.0. The triggers are the active input profile's
    /// `Keyboard` binds (`PlayerInput.Triggers.Current`, resolved from
    /// `CurrentProfile.KeyStatus`; default `OemPlus`/`OemMinus`,
    /// `PlayerInput.cs:2088-2127` / `input_profiles.rs` `KB`) — not fixed keys.
    /// Skipped while `Main.inFancyUI` is open: the in-game overlays, plus the
    /// Keybinds panel (`IngameFancyUI.OpenKeybinds` sets `inFancyUI`,
    /// `IngameFancyUI.cs:59-62`; the port hosts it as
    /// `ingame_options.controls_open`).
    pub(crate) fn update_view_zoom_keys(&mut self) {
        // S1-B-5: TR_ZOOM pins the zoom for screenshots and must not be moved
        // by key input (and must not widen the vanilla 1.0..2.0 clamp).
        if self.zoom_pinned {
            return;
        }
        // `Main.cs:17078`: `if (!inFancyUI)`. `inFancyUI` is the in-game
        // overlays only (`IngameFancyUI.cs:77`/`:133` via `OpenUIState` /
        // `OpenVirtualKeyboard`: bestiary, achievements, keybinds, chest/sign
        // editors, and the emote wheel `IngameFancyUI.OpenUIState(new
        // UIEmotesMenu())` `:43537`, the port's `emotes.menu_open`). The hair
        // window (`OpenHairWindow`, `Main.cs:44800-44835`) leaves `inFancyUI`
        // false, so it does NOT block the zoom keys. The title/front screens
        // are `gameMenu`, where `inFancyUI` stays false and the zoom keys DO
        // run (`DoUpdate_HandleInput` precedes the gameMenu return,
        // `:17433-17441`); the port's keyboard fronts carry both editors.
        // `ingame_options.controls_open` is the port's stand-in for
        // `IngameFancyUI.OpenKeybinds`' `inFancyUI = true`.
        // A09-0239: `UIDebugCommandsList`/`UIDebugLoadoutsList` open through
        // `IngameFancyUI.OpenUIState` too (`ToolkitDebugCommands.cs:45`/`:887`),
        // as does `UIWorldGenDebug.Open` in-world (`UIWorldGenDebug.cs:855`).
        if self.achievements_open
            || self.bestiary_open
            || self.emotes.menu_open
            || self.chest_editing()
            || self.sign_editing()
            || self.ingame_options.controls_open
            || self.debug_commands_open
            || self.debug_loadouts_open
            || self.worldgen_debug_open
        {
            return;
        }
        // `PlayerInput.cs:1506-1510`: inside the game menu (`Main.gameMenu &&
        // !WritingText`) the active profile is `KeyboardUI`, whose KeyStatus
        // carries no `ViewZoomIn`/`ViewZoomOut` rows (`:2128-2145`), so OemPlus/
        // OemMinus are dead on the title/front/legacy pages. A writing-text
        // page keeps the `Keyboard` profile, and `WritingText` clears its
        // pressed-key list (`:1516-1519`), so only mouse binds survive there.
        // The in-game Manage Controls window (`in_game_keybinds`) is
        // `IngameFancyUI` (`gameMenu == false`) and keeps the `Keyboard` rows.
        let game_menu = self.front.is_some()
            || self.menu.as_ref().is_some_and(|m| !m.in_game_keybinds);
        let profile_mode = if game_menu && !self.menu_front_writing_text() {
            crate::input_profiles::InputMode::KeyboardUi
        } else {
            crate::input_profiles::InputMode::Keyboard
        };
        let writing_text = self.text_input_active() || self.menu_front_writing_text();
        let key_limit = if writing_text { 0 } else { usize::MAX };
        let mouse = self.mouse_held();
        let (zoom_in, zoom_out) = {
            let profile = self.ingame_options.controls.registry.current();
            let held = |binds: &[String]| {
                binds.iter().any(|name| {
                    crate::input_map::bind_name_held(
                        name,
                        self.keys.iter().take(key_limit),
                        mouse,
                    )
                })
            };
            (
                held(profile.keys(profile_mode, "ViewZoomIn")),
                held(profile.keys(profile_mode, "ViewZoomOut")),
            )
        };
        let mut changed = false;
        if zoom_in {
            self.zoom = (self.zoom + 0.02).clamp(1.0, 2.0);
            changed = true;
        }
        if zoom_out {
            self.zoom = (self.zoom - 0.02).clamp(1.0, 2.0);
            changed = true;
        }
        if changed {
            self.settings.zoom = self.zoom;
        }
    }

    /// `Main.MaxWorldViewSize` (`Main.cs:760-762`): the design view the zoom
    /// floor keeps the world inside.
    pub(crate) const MAX_WORLD_VIEW_SIZE: (f32, f32) = (1920.0, 1200.0);
    /// `Main.SupportWideScreen` (`Main.cs:1927`) — the C# init `false`
    /// (`Main.cs:1927`). The port has no settings row for it (the settings
    /// work owns the row), so the computed arm runs (S1-G-7).
    pub(crate) const SUPPORT_WIDE_SCREEN: bool = false;

    /// `Main.ForcedMinimumZoom` (`Main.cs:63694-63700`, computed per draw):
    /// `max(max(1f, screenWidth / MaxWorldViewSize.X), screenHeight /
    /// MaxWorldViewSize.Y)` — the zoom floor that keeps the visible world
    /// inside the design size. `Main.SupportWideScreen` forces it to 1f
    /// (`:63697-63700`). The two view matrices consume it split:
    /// `BackgroundViewMatrix.Zoom = ForcedMinimumZoom` (`:63703`) and
    /// `GameViewMatrix.Zoom = ForcedMinimumZoom * Clamp(GameZoomTarget, 1f,
    /// 2f)` (`:63704`) — the port's `zoom` is that clamp (S1-B-5).
    pub(crate) fn forced_minimum_zoom(screen: (f32, f32)) -> f32 {
        if Self::SUPPORT_WIDE_SCREEN {
            return 1.0;
        }
        let val = screen.0 / Self::MAX_WORLD_VIEW_SIZE.0;
        let y_arm = screen.1 / Self::MAX_WORLD_VIEW_SIZE.1;
        val.max(1.0).max(y_arm)
    }

    /// `Main.GameViewMatrix.RenderZoom` (`Main.cs:63704`,
    /// `SpriteViewMatrix.cs:98`/`:149-154`): the `ForcedMinimumZoom` floor
    /// times the clamped game zoom, snapped to 1/128 with banker's rounding
    /// (`Utils.Round(_zoom / (1 / 128)) * (1 / 128)`; c2222-c2225).
    pub(crate) fn render_zoom(&self, screen: Vec2) -> f32 {
        let raw = Self::forced_minimum_zoom((screen.x, screen.y)) * self.zoom;
        (raw / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0)
    }

    /// c23806: the `RenderZoom` the last draw wrote (`Main.cs:63704`) — the
    /// value the update half reads (`PlayerInput.cs:2570`) and the draw-time
    /// clamp sees (`DoDraw_UpdateCameraPosition` runs before `:63704`).
    pub(crate) fn render_zoom_last_draw(&self, screen: Vec2) -> f32 {
        Self::forced_minimum_zoom((screen.x, screen.y)) * self.last_draw_zoom
    }

    /// A09-0057 — the update-half `RenderZoom`: the 1/128-snapped product of
    /// the LAST draw's `GameViewMatrix.Zoom` (`Main.cs:63704`). The update
    /// pass (`DoUpdate_HandleInput` → `UpdateViewZoomKeys` → `SetZoom_MouseInWorld`)
    /// runs before this tick's zoom keys reach the draw, so `Main.GameViewMatrix.RenderZoom`
    /// is still the previous draw's snapped value (`PlayerInput.cs:2570`).
    pub(crate) fn update_render_zoom(&self, screen: Vec2) -> f32 {
        let raw = self.render_zoom_last_draw(screen);
        (raw / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0)
    }

    /// `Main.MouseWorld` (`Main.cs:2946-2957`) over `PlayerInput.SetZoom_MouseInWorld`
    /// (`PlayerInput.cs:2563-2577`): the world point under the pointer.
    ///
    /// The world draw maps `world -> (world - camera) * RenderZoom + screen/2`
    /// (`app/frame/draw.rs`, `world_zoom`; `Main.cs:63704`), so the inverse
    /// divides by `RenderZoom = ForcedMinimumZoom * zoom`, **not** the bare
    /// `GameZoomTarget` the old call sites used — at a 2560x1440/4K backbuffer
    /// the bare zoom tile drifted from the cursor by the floor factor (B04).
    /// `SetZoom_MouseInWorld` stores `Main.mouseX/mouseY` as `(int)` of
    /// `screen/2 + (mouse - screen/2) / RenderZoom` (`:2571-2573`), and
    /// `MouseWorld` adds `screenPosition` (`camera - screen/2`, `:2950`), so
    /// the zoomed offset is truncated to whole pixels before the camera add.
    /// `_originalMouseX/Y` are ints (`CacheOriginalInput`, `PlayerInput.cs:938-939`;
    /// `MouseX = (int)(MouseInfo.X * RawMouseScale.X)`, `:1426-1427`), so the
    /// pointer is truncated to whole pixels BEFORE the zoom divide (`:2566-2573`).
    /// A09-0057: `SetZoom_MouseInWorld` runs in the update pass before this
    /// tick's zoom keys reach the draw (`Main.cs:18656-18660`), so it divides
    /// by the LAST draw's `GameViewMatrix.RenderZoom` (`:63704`), not the
    /// just-mutated `zoom` (`update_render_zoom`).
    pub(crate) fn mouse_world(&self, screen: Vec2) -> Vec2 {
        self.mouse_world_with_zoom(screen, self.update_render_zoom(screen))
    }

    /// [`Self::mouse_world`] over an explicit 1/128-snapped `RenderZoom`: the
    /// update pass feeds the last draw's zoom, while the draw-phase capture
    /// interface (`CaptureInterface.cs:956` calls `PlayerInput.SetZoom_World`
    /// after the draw already rebuilt `GameViewMatrix.Zoom`) feeds the current
    /// draw's `render_zoom(screen)`.
    pub(crate) fn mouse_world_with_zoom(&self, screen: Vec2, render_zoom: f32) -> Vec2 {
        let mouse = Vec2::new((self.mouse_pos.x as i32) as f32, (self.mouse_pos.y as i32) as f32);
        let half = screen * 0.5;
        let scaled = half + (mouse - half) / render_zoom;
        let truncated = Vec2::new((scaled.x as i32) as f32, (scaled.y as i32) as f32);
        let screen_position = self.camera - half;
        let mut result = screen_position + truncated;
        if self.player.as_ref().is_some_and(|p| p.grav_dir == -1.0) {
            // A09-0240 / `Main.cs:2951-2954`: under reversed gravity
            // `result.Y = screenPosition.Y + screenHeight - mouseY`.
            result.y = screen_position.y + screen.y - truncated.y;
        }
        result
    }

    /// `Main.DoUpdate_AnimateDiscoRGB`: step the shared disco-ball colour cycle.
    pub(crate) fn advance_disco(&mut self) {
        world_sim::clock::advance_disco(self);
    }

    /// The front-end half of `Main.UpdateAudio` (`Main.cs:11320`): the audio
    /// clock runs on every frame, so the title/character/world screens are
    /// not silent (BUG-01). `Main.UpdateAudio_DecideOnNewMusic`'s `gameMenu`
    /// arm (`Main.cs:12719-12795`) picks the title track; the worldgen seed
    /// flags it reads are the `WorldGen` statics, which only the RUNNING
    /// generation job has written — the loading screen (`UIWorldLoad`) is
    /// their live screen, and every other front screen plays the plain title.
    pub(crate) fn update_menu_music(&mut self) {
        // `Main.UpdateAudio_DecideOnNewMusic`'s `gameMenu` arm
        // (`Main.cs:12719-12756`) reads the `WorldGen` seed statics, which
        // `WorldGen.Reset` writes when GENERATION starts (`WorldGen.cs:11141-11149`).
        // While the creation screens are open those statics are the
        // previous/default values (vanilla plays the plain 51 title); the
        // seed theme starts on the `UIWorldLoad` screen, where the port's
        // generation job holds the resolved flags. Reading the creation
        // draft here was one screen too early and missed the loading screen.
        let (menu_flags, menu_micro_flags) = match self.front.as_ref() {
            Some(FrontScreen::WorldLoad(state)) => {
                // `WorldGen.Reset`'s seed statics (`WorldGen.cs:11141-11149`)
                // include `remixWorldGen` and `everythingWorldGen`/
                // `Main.zenithWorld`, which the audio ladder reads
                // (`Main.cs:12723-12756`). `WorldLoadFlags` carries only the
                // loading-screen message booleans, so take the running job's
                // full resolved `SeedFlags` and OR the display flags as the
                // no-job fallback.
                let job_flags = self.world_gen_job.as_ref().map(|j| j.seed_flags);
                let flags = menu_seed_flags(&state.flags, job_flags);
                let micro = self
                    .world_gen_job
                    .as_ref()
                    .map(|j| j.micro_flags)
                    .unwrap_or_default();
                (flags, micro)
            }
            _ => (
                tr_core::seeds::SeedFlags::default(),
                tr_core::seeds::MicroSeedFlags::default(),
            ),
        };
        // `Main.menuMode == 3000` (`:12486-12489`): the credits page's
        // JourneysEnd (89) — the legacy menu owns that page.
        let menu_credits = self
            .menu
            .as_ref()
            .is_some_and(|m| m.page == menu::Page::Credits);
        self.music.update(audio::MusicEnv {
            music_volume: self.settings.music_volume,
            menu: true,
            menu_flags,
            menu_micro_flags,
            menu_credits,
            // `Main.cs:12758-12789` title tail: the TitleMusic option
            // (`"TitleMusic"` in config.json, `Main.cs:4767`). The port loads
            // its assets before the menu loop starts (`_isAsyncLoadComplete`
            // true, `:53980`) and has no sun/moon-grab `playOldTile` state.
            title_music_style: self.settings.title_music_style,
            title_music_style_random: self.settings.title_music_random,
            play_old_tile: false,
            async_load_complete: true,
            // `Main.activeMusicBox = -1` — the derived default 0 is the first
            // box's id, which would override the title track.
            music_box: -1,
            ..Default::default()
        }, self.rngs.global());
    }

    /// Fixed 60 Hz liquid stepping; `Liquid.UpdateLiquid` itself runs every second
    /// tick, matching the original 30 Hz rate.
    pub(crate) fn update_liquids(&mut self, dt: f32) {
        world_sim::liquids::update_liquids(self, dt);
    }

    /// Fixed 60 Hz `WaterfallManager.UpdateFrame` (the animation counters).
    /// E6-12: `FindWaterfalls` runs from the draw half (`find_waterfalls_at_draw`).
    pub(crate) fn update_waterfalls(&mut self, dt: f32) {
        world_sim::liquids::update_waterfalls(self, dt);
    }

    pub(crate) fn update_wiring(&mut self, dt: f32) {
        world_sim::wiring::update_wiring(self, dt);
    }

    /// The tile-entity pass (`WorldGen.cs:71507`'s
    /// `TileEntity.PerformUpdates`): the logic sensors scan their state and
    /// fire the wire trips (M7-TE-2).
    pub(crate) fn update_tile_entities(&mut self, dt: f32) {
        world_sim::tile_entities::update_tile_entities(self, dt);
    }

    /// The world-growth pass (`UpdateWorld`'s rate loops, M7-GROWTH-1).
    pub(crate) fn update_growth(&mut self, dt: f32) {
        world_sim::growth::update_growth(self, dt);
    }

    /// `Main.GetPreferredBGStyleForPlayer` (`Main.cs:65940-66018`): the surface
    /// background style wanted by the biome around the scene centre.
    ///
    /// Both former deviations are closed on the merged state: the forest
    /// branch resolves 10/11/12 through `Main.treeX` + the four packed sets
    /// (W4-g70), and the desert-variant styles 5/13/14 are live since the
    /// W4-g71 desert-set port.
    pub(crate) fn preferred_bg_style(&self) -> i32 {
        // `Main.SceneMetrics.Zone*`, read in the C#'s order.
        let m = &self.scene_metrics;
        if m.zone_beach {
            if m.zone_hallow {
                6
            } else if m.zone_corrupt {
                if m.blood_tile_count <= m.evil_tile_count {
                    1
                } else {
                    8
                }
            } else if m.zone_crimson {
                8
            } else if m.honey_block_count <= 400 {
                4
            } else {
                3
            }
        } else if m.zone_glowshroom {
            9
        } else if m.zone_desert {
            // `Main.cs:65967-65981` — the branch order lives in `biome.rs` so the
            // witness can drive it without an App.
            crate::biome::desert_preferred_style(
                m.zone_corrupt,
                m.zone_crimson,
                m.zone_hallow,
                m.evil_tile_count,
                m.blood_tile_count,
                m.holy_tile_count,
            )
        } else if m.zone_hallow {
            6
        } else if m.zone_corrupt {
            if m.blood_tile_count <= m.evil_tile_count {
                1
            } else {
                8
            }
        } else if m.zone_crimson {
            8
        } else if m.zone_jungle {
            3
        } else if m.zone_snow {
            7
        } else {
            // `Main.cs:66002-66016`: the screen-centre column picks the
            // forest set — `num2 = (screenPosition.X + screenWidth / 2) / 16`.
            // The port's `camera` is the view centre, so `camera.x / 16` is
            // that column (`screenPosition.X + screenWidth / 2 == camera.x`).
            let num2 = (self.camera.x / TILE_PX) as i32;
            let [x0, x1, x2] = self.world.tree_x;
            if num2 >= x0 {
                if num2 < x1 {
                    10
                } else if num2 >= x2 {
                    12
                } else {
                    11
                }
            } else {
                0
            }
        }
    }

    /// `Main.waterStyle = Main.CalculateWaterStyle()` (`Main.cs:59084`): the
    /// live water sheet the draw/rain/splash consumers read. Built from the
    /// scene scan (`SceneMetrics`), the live `Main.bgStyle` and the world's
    /// blood-moon/day flags — the faithful inputs, not a camera tile probe.
    pub(crate) fn water_style(&self) -> usize {
        crate::biome::calculate_water_style_with_fountain(
            &self.world,
            &self.scene_metrics,
            self.bg_style,
            self.scene_metrics.active_fountain_color,
        )
    }

    /// `Main.cs:65727-65762` — the `gameMenu` background-style override.
    /// `seeds` are the persisted runtime flags (`Main.notTheBeesWorld`,
    /// `Main.remixWorld`, `Main.dayTime`) for the base day/night/bees arm;
    /// `gen` / `gen_vampire` are the generation-only `WorldGen` statics
    /// (`WorldGen.drunkWorldGen`, `onlyShimmerOceanWorldsGeneration`,
    /// `WorldGen.notTheBees`, `Main.vampireSeed` from the generation options —
    /// set in `WorldGen.Reset`, cleared in `GenerateWorld`'s `finally`,
    /// `WorldGen.cs:11123-11150`). Returns
    /// `(preferredBGStyleForPlayer, bgStyle)`: `preferred` is captured from the
    /// base arm BEFORE the drunk tail overrides the drawn style
    /// (`Main.cs:65730-65760`).
    fn menu_bg_style(
        day_time: bool,
        seeds: tr_core::seeds::SeedFlags,
        gen_flags: tr_core::seeds::SeedFlags,
        gen_vampire: bool,
    ) -> (i32, i32) {
        use tr_core::seeds::SeedFlags;
        let remix = seeds.contains(SeedFlags::REMIX);
        let not_the_bees = seeds.contains(SeedFlags::NOT_THE_BEES);
        let base = if !day_time {
            1
        } else if not_the_bees && !remix {
            3
        } else {
            0
        };
        if !gen_flags.contains(SeedFlags::DRUNK) {
            return (base, base);
        }
        let drawn = if crate::audio::shimmer_ocean_generation(gen_flags) {
            6
        } else if gen_vampire {
            8
        } else if gen_flags.contains(SeedFlags::NOT_THE_BEES) {
            3
        } else {
            9
        };
        (base, drawn)
    }

    /// `Main.DrawBG` (the cross-fade half): `UpdateBGVisibility_BackLayer` +
    /// `UpdateBGVisibility_FrontLayer`, then the style/delay timers.
    ///
    /// `backgroundLayerTransitionSpeed = 0.05` per drawn frame, so a full
    /// transition takes 20 frames once the delay elapses.
    pub(crate) fn update_bg_visibility(&mut self) {
        let mut preferred = self.preferred_bg_style();
        // `Main.cs:65713-65726` — the `bgDelay` prelude runs EVERY draw,
        // including the instant-transition frames: `if (bgDelay < 0)
        // bgDelay++ else if (preferred != bgStyle) HandleBackgroundTransition
        // else if (bgDelay > 0) bgDelay--`.
        //
        // a13-mod-04-3: the handler is the *instant* variant. The forest
        // stone-swap arm (`Main.cs:65791-65802`) needs the live counter
        // (`App::bg_instant` ≈ `Main.instantBGTransitionCounter`) and the four
        // `treeBG` slots (`World::forest_bg_styles`; `WorldGen.cs:8044-8062`
        // maps 0→treeBG1, 10→BG2, 11→BG3, 12→BG4). The C# gate is
        // `!gameMenu & IsForest(bgStyle) & IsForest(preferred)`; while the
        // in-game menu / front end is up (`App` maps `Main.gameMenu` to
        // `menu.is_some() || front.is_some()`, see `spawn_ctx`) that arm is
        // skipped through the `game_menu` parameter and the delay path runs.
        // A09-0058 / `Main.cs:65726-65740`: the in-world virtual keyboard
        // (`Main.InGameUI`: sign edit / chest rename / debug search) is not
        // `Main.gameMenu` — it must not force the menu background.
        let in_world_keyboard = matches!(
            self.front.as_ref(),
            Some(FrontScreen::Keyboard(s))
                if matches!(
                    s.tail,
                    KeyboardTail::ChestRename
                        | KeyboardTail::SignEdit
                        | KeyboardTail::DebugCommandSearch
                        | KeyboardTail::DebugLoadoutSearch
                )
        );
        let menu_open = self.menu.is_some() || (self.front.is_some() && !in_world_keyboard);
        let forest_bgs = self.world.forest_bg_styles.map(i32::from);
        // `Main.cs:63642-63644`: `if (gameMenu || netMode == 2) bgDelay = 1000;`
        // runs in DoDraw BEFORE DrawBG (F568 c3144 — the menu/server pin of
        // the background delay), so the prelude below sees the pinned delay.
        // A09-0242: only the `gameMenu` term applies — the port has no
        // dedicated server process, and `NetRole::Host` is Host & Play, the
        // C# HostAndPlay client process (`netMode == 1`, A09-0068).
        if menu_open {
            self.bg_delay = 1000;
        }
        advance_bg_style_with_instant_menu(
            &mut self.bg_style,
            &mut self.bg_delay,
            preferred,
            &mut self.bg_instant,
            forest_bgs,
            menu_open,
        );
        // `Main.cs:65727-65762` — the `gameMenu` background override:
        // `backgroundLayerTransitionSpeed = 0.02f`; `!dayTime` forces style 1
        // (night), else not-the-bees (non-remix) style 3, else 0; the drunk
        // family then overrides the drawn style (shimmer-ocean 6, vampire 8,
        // not-the-bees 3, plain drunk 9). `preferredBGStyleForPlayer = bgStyle`
        // is consumed by the unconditional instant arm below.
        if menu_open {
            use tr_core::seeds::{MicroSeedFlags, SeedFlags};
            // A07-0044 / `Main.cs:65743-65761`: the drunk-family tail keys on
            // the generation-only `WorldGen` statics (`drunkWorldGen`,
            // `onlyShimmerOceanWorldsGeneration`, `notTheBees`), set by
            // `WorldGen.Reset` and cleared in `GenerateWorld`'s `finally`
            // (`WorldGen.cs:11123-11142`). C#'s worldgen runs as a task
            // (`WorldGen.cs:6567`) while the loading screen draws, so the
            // port's `FrontScreen::WorldLoad` + running job own those statics
            // (A07-0018); outside it they are empty and the persisted
            // `world.seeds` DRUNK/vampirism bits must not drive this block.
            let (gen_flags, gen_vampire) = match self.front.as_ref() {
                Some(FrontScreen::WorldLoad(state)) => {
                    let flags = menu_seed_flags(
                        &state.flags,
                        self.world_gen_job.as_ref().map(|j| j.seed_flags),
                    );
                    let vampire = self.world_gen_job.as_ref().is_some_and(|j| {
                        j.micro_flags.contains(MicroSeedFlags::VAMPIRISM)
                    });
                    (flags, vampire)
                }
                _ => (SeedFlags::default(), false),
            };
            let (preferred_style, drawn_style) = Self::menu_bg_style(
                self.world.day_time,
                self.world.seeds,
                gen_flags,
                gen_vampire,
            );
            preferred = preferred_style;
            self.bg_style = drawn_style;
        }
        let mut speed = if menu_open {
            0.02 // `Main.backgroundLayerTransitionSpeed` (`:65729`)
        } else {
            0.05 // `Main.backgroundLayerTransitionSpeed` (`:65714`)
        };
        // `Main.cs:65763-65768`: `if (instantBGTransitionCounter > 0) {
        // instantBGTransitionCounter--; bgStyle = preferredBGStyleForPlayer;
        // backgroundLayerTransitionSpeed = 1f; }` — unconditional, runs after
        // (and overrides) the `gameMenu` block.
        if self.bg_instant > 0 {
            self.bg_instant -= 1;
            self.bg_style = preferred;
            speed = 1.0;
        }
        advance_bg_alphas(
            &mut self.bg_alpha_front,
            &mut self.bg_alpha_far,
            self.bg_style,
            self.world.jungle_bg_style as i32,
            self.world.hallow_bg_style as i32,
            &self.world.desert_bg_set(),
            speed,
        );
    }

    /// `Main.DoUpdate_AnimateBackgrounds` (`Main.cs:19930-19936`, called at
    /// `:17327`): step the four forest sets' animated hill families once per
    /// world update, in slot order.
    pub(crate) fn update_animate_backgrounds(&mut self) {
        self.forest_bg_anim.update(&mut self.forest_hills);
    }

    /// `WorldGen.BackgroundsCache.UpdateFlashValues` (`Main.cs:17493`): the
    /// 0.05-per-update decay of the style-change flashes.
    pub(crate) fn update_bg_flash_values(&mut self) {
        self.bg_flash.update_flash_values();
    }

    /// Rain runs on its own 60 Hz accumulator; drops are simulated at the original
    /// per-tick velocity regardless of frame rate.
    pub(crate) fn update_rain(&mut self, dt: f32, screen: Vec2) {
        world_sim::weather::update_rain(self, dt, screen);
    }

    pub(crate) fn update_npcs(&mut self, dt: f32) {
        world_sim::npcs::update_npcs(self, dt);
        // The shop closes when the seller leaves (the NPC's death/retreat
        // invalidates the index).
        if let Some(i) = self.shop_npc {
            if self.npcs.get(i).map(|n| n.hp > 0) != Some(true) {
                self.close_shop();
            }
        } else if self.shop_closed_flag {
            self.shop_closed_flag = false;
        }
    }

    /// Audit 4 c2161 — re-resolves the NPC-index latches after `world_sim`
    /// compacts `app.npcs` (`retain`/`remove`): `talk_npc`/`shop_npc` hold
    /// Vec indices, so removing an earlier slot would otherwise bind them to a
    /// different NPC (C#'s `Main.npc[]` slots are fixed and never shift).
    /// `talk_uid`/`shop_uid` are the `Npc.uid`s captured before the
    /// compaction; a vanished NPC clears its latch (the `SetTalkNPC(-1)`
    /// close: chat text cleared, mood reset) or closes the shop.
    /// c13417 — the local player's commanded minion target as its stable
    /// `Npc.uid`: `Player.MinionAttackTargetNPC` holds a dense `app.npcs`
    /// index where C# stores a fixed `Main.npc[]` slot (`Player.cs:57672-57686`),
    /// so the index must be re-resolved across every `app.npcs` compaction.
    /// Captured BEFORE the compaction and passed to [`Self::remap_npc_latches`]
    /// (`None` when there is no target).
    pub(crate) fn minion_target_uid(&self) -> Option<u32> {
        let p = self.player.as_ref()?;
        if p.minion_attack_target_npc < 0 {
            return None;
        }
        self.npcs
            .get(p.minion_attack_target_npc as usize)
            .map(|n| n.uid)
    }

    pub(crate) fn remap_npc_latches(
        &mut self,
        talk_uid: Option<u32>,
        shop_uid: Option<u32>,
        minion_uid: Option<u32>,
    ) {
        let talk = talk_uid.and_then(|u| self.npcs.iter().position(|n| n.uid == u));
        if talk.is_none() && self.talk_npc.is_some() {
            self.set_talk_npc(None);
            self.npc_chat_text.clear();
            self.shop_mood = 1.0;
        }
        self.talk_npc = talk;
        let shop = shop_uid.and_then(|u| self.npcs.iter().position(|n| n.uid == u));
        if shop.is_none() && self.shop_npc.is_some() {
            self.close_shop();
        } else {
            self.shop_npc = shop;
        }
        // c13417 — the commanded minion target (dense index) follows its
        // stable `Npc.uid`; a vanished target clears to -1.
        self.remap_minion_target(minion_uid);
    }

    /// c13417 — re-resolves the local player's `minion_attack_target_npc`
    /// dense index from the `minion_uid` captured before an `app.npcs`
    /// compaction (death/despawn retain, wyvern deactivation, catch).
    pub(crate) fn remap_minion_target(&mut self, minion_uid: Option<u32>) {
        let minion = minion_uid
            .and_then(|u| self.npcs.iter().position(|n| n.uid == u))
            .map_or(-1, |i| i as i32);
        if let Some(p) = self.player.as_mut() {
            if p.minion_attack_target_npc >= 0 {
                p.minion_attack_target_npc = minion;
            }
        }
    }

    /// `ItemSlot.UpdateInterface` (`ItemSlot.cs:516-521`, per-update at
    /// `Main.cs:17321`): the savings currency latch resets when the inventory
    /// closes or the talk ends (`talkNPC == -1`; A09-0059). Update-side, so it
    /// also rides the fullscreen map / hidden-UI early-return tail of
    /// `in_world_click_cluster` (c1819).
    pub(crate) fn update_shop_savings_latch(&mut self) {
        let talking = self.talk_npc.is_some();
        if !self.inventory_open || !talking {
            self.custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
        }
    }

    /// `Main.DrawInventory`'s shop-close rule (`Main.cs:42878-42881`):
    /// `npcShop > 0 && (!playerInventory || talkNPC == -1)` →
    /// `SetNPCShopIndex(0)`. A09-0059: the talk term reads `talk_npc` directly —
    /// when a live talk ends while the shop is still open (`talk_to_npc` /
    /// `SetTalkNPC(-1)` paths) the shop closes like the C#. Runs in the click
    /// cluster beside the other interface handlers (the C# runs it inside
    /// `DrawInventory`).
    pub(crate) fn update_shop_close(&mut self) {
        // `Main.cs:42878` + `ItemSlot.UpdateInterface` (`ItemSlot.cs:516-521`):
        // the shop closes and the savings currency latch resets when the
        // inventory closes or the talk ends (`talkNPC == -1`, A09-0059).
        let talking = self.talk_npc.is_some();
        if self.shop_npc.is_some() && (!self.inventory_open || !talking) {
            self.close_shop();
        }
        if !self.inventory_open || !talking {
            self.custom_currency_for_savings = crate::custom_currency::CURRENCY_NONE;
        }
    }

    /// One unit of the shop buy — `ItemSlot.HandleShopSlot`'s loop body
    /// (`UI/ItemSlot.cs:2053-2095`) with the `BuyItem` charge
    /// (`Player.BuyItem`, `Player.cs:35737-35742`, called at
    /// `UI/ItemSlot.cs:2038`): the purse covers the row's buying value
    /// → deduct, memo the purchase (`shopSellbackHelper.Add`, `:2084-2087`
    /// — plain-currency non-buyOnce rows only), push ONE unit onto the
    /// cursor (`Main.mouseItem`, `:2075-2088` — the vanilla buy lands on
    /// the CURSOR, not the inventory) and deplete a buyOnce row
    /// (`:2090-2093`). The caller gates the cursor room and plays the
    /// first-unit cue. Returns false when the purse is short, the slot is
    /// out of range or the row is air.
    ///
    /// S1-P-i54: the Digit1 shop-buy arm is gone (vanilla `Hotbar1` always
    /// selects, `Player.cs:25095-25097`; the shop buys are mouse-only,
    /// `ItemSlot.cs:1220`/`:1650`). The consumer is the shop-grid click
    /// (`app/clicks.rs`).
    ///
    /// Deviation: the PLAIN-currency charge rides the port's aggregate
    /// `App.coins` purse (the recorded coin model, ANALYSIS) — the C#
    /// `BuyItem` spends the inventory + bank coin stacks through
    /// `TryPurchasing`. The special-currency arm (the Tavernkeep's medal
    /// rows) IS ported: `custom_currency.rs` spends the real 3817 stacks
    /// across the inventory + the four banks with the restore-on-fail.
    pub(crate) fn buy_shop_item(&mut self, slot: usize) -> bool {
        // `ItemSlot.HandleShopSlot` (`UI/ItemSlot.cs:2059-2060`): the
        // charge is `GetItemExpectedPrice`'s buying value for the stock
        // ROW (the row's `shopCustomPrice`/`buyOnce` ride
        // `Item.GetStoreValue`, `Item.cs:49901-49908`).
        let Some(entry) = self.shop_stock.get(slot) else {
            return false;
        };
        if entry.item == 0 || entry.stack == 0 {
            return false; // `:2043`'s `inv[slot].type <= 0` / `:2060`'s stack gate
        }
        // W4-g58 final: the charge reads the TALK-OPEN LATCH
        // (`currentShoppingSettings.PriceAdjustment`, `Player.cs:35382-35388`
        // — the ONLY write site is `Player.SetTalkNPC` `:4389`), not the
        // shop-open `shop_mood` capture: the vanilla shop button's
        // Condition requires `TalkNPCType == npc.type` (`NPCInteractions.cs`
        // Shop), so the talk latch is always live at the buy. Same shape as
        // the reforge repoint (`13be13a6a`, `Main.cs:41591`).
        let price = crate::shop::buy_price_row(
            entry,
            self.discount_available,
            self.shopping_settings.price_adjustment,
        ) as u64;
        // `Player.BuyItem`'s custom-currency arm (`Player.cs:35737-35742`)
        // → `CustomCurrencyManager.BuyItem` (`CustomCurrencyManager.cs:
        // 69-119`): the medal wallet counts the inventory grid + its coin
        // rows (the C# inventory minus the ammo+trash tail 54..58) + the
        // four banks and spends the 3817 stacks through
        // `CustomCurrencySingleCoin.TryPurchasing` — the full-cache restore
        // on a failed spend rides `custom_currency.rs`. The plain purse
        // keeps the recorded aggregate `App.coins` model (ANALYSIS).
        let special = entry.shop_special_currency;
        if special != crate::custom_currency::CURRENCY_NONE {
            let Some(p) = self.player.as_mut() else {
                return false; // no player = no wallet (the C# always has one)
            };
            // One destructuring borrow of the bank array — four indexed
            // `as_mut_slice()` calls would re-borrow `p.banks` each time.
            let [b0, b1, b2, b3] = &mut p.banks;
            let ok = crate::custom_currency::buy_with_currency(
                price as i64,
                [
                    self.inventory.as_mut_slice(),
                    self.equip.coins.as_mut_slice(),
                    b0.as_mut_slice(),
                    b1.as_mut_slice(),
                    b2.as_mut_slice(),
                    b3.as_mut_slice(),
                ],
            );
            if !ok {
                return false; // `:77-80`'s short-wallet refusal / the restore
            }
        } else if self.coins < price {
            return false;
        }
        // `:2075-2083` — an air cursor takes the row's kind (and prefix);
        // the unit rides the cursor stack (`:2088`).
        if self.mouse_item.count == 0 {
            self.mouse_item = ItemSlot {
                kind: entry.item,
                name: crate::itemdata::ITEMS[entry.item as usize].name,
                count: 0,
                prefix: entry.prefix,
            };
        }
        // `:2084-2087` — the sellback memo: plain-currency non-buyOnce rows
        // only (`!inv[slot].buyOnce && inv[slot].shopSpecialCurrency == -1`
        // — the medal rows never memo).
        if !entry.buy_once && special == crate::custom_currency::CURRENCY_NONE {
            // `ItemShopSellbackHelper.Add(inv[slot])` (`:2084-2087`) memos the
            // whole STOCK ROW: `ItemMemo.stack = item.stack` and `Add` sums
            // it, so a multi-unit row records its full stack (not 1).
            self.shop_sellback.add(entry.item, entry.prefix, entry.stack);
        }
        self.mouse_item.count += 1;
        // `:2090-2093` — a buyOnce row depletes; at 0 it turns to air
        // (`SetDefaults(0)`, `Item.cs:48685-48688`).
        let entry = &mut self.shop_stock[slot];
        if entry.buy_once {
            entry.stack = entry.stack.saturating_sub(1);
            if entry.stack == 0 {
                *entry = crate::shop::ShopEntry {
                    item: 0,
                    when: crate::shop::StockWhen::Always,
                    shop_custom_price: None,
                    shop_special_currency: -1,
                    buy_once: false,
                    is_a_shop_item: false,
                    prefix: 0,
                    stack: 0,
                    value: None,
                };
            }
        }
        if special == crate::custom_currency::CURRENCY_NONE {
            self.coins -= price; // the medal arm already spent the wallet
        }
        true
    }

    /// `Player.SellItem`'s transaction half (`Player.cs:35168-35329`) over
    /// the port's purse: the payout (`shop::sell_payout` — the ÷5, the
    /// stack multiply and the sellback refund) lands in `App.coins`;
    /// returns the payout, or 0 on the `calcForSelling <= 0` refusal
    /// (`:35170-35174`). The C# spawns the payout as coin stacks through
    /// the four denomination loops (74/73/72/71, descending slots 53→0,
    /// `DoCoins` carrying at 100) and restores the cloned inventory when
    /// no room exists (`:35321-35328`) — the aggregate purse cannot fill
    /// up, so the refusal half folds out (the recorded coin-model
    /// deviation, ANALYSIS). The item removal + `AddItemToShop` ride the
    /// caller (`ItemSlot.cs:854-867`/`:1225-1238`).
    pub(crate) fn sell_item(&mut self, item: &ItemSlot) -> i64 {
        let value = crate::prefix::prefixed_stats(item.kind, item.prefix)
            .map(|s| s.value)
            .unwrap_or(crate::itemdata::ITEMS.get(item.kind as usize).map_or(0, |d| d.value));
        let amount = self.shop_sellback.get_amount(item.kind, item.prefix);
        // W4-g58 final: `Player.SellItem` prices through
        // `GetItemExpectedPrice` (`Player.cs:35170` → `:35383`/`:35388`),
        // which DIVIDES by the TALK-OPEN LATCH — the same repoint as the
        // buy above (`shop_mood` stays the f37 shop-open capture).
        let payout = crate::shop::sell_payout(
            value,
            false,
            false,
            self.discount_available,
            self.shopping_settings.price_adjustment,
            item.count,
            amount,
        );
        if payout <= 0 {
            return 0;
        }
        self.coins += payout as u64;
        payout
    }

    /// The reforge slot transfer (`ItemSlot.Handle(ref reforgeItem, 5)`,
    /// `ItemSlot.cs:588-597` → `LeftClick`'s action-1 arms). The ctx-5
    /// movement gate (`PickItemMovementAction`, `ItemSlot.cs:1515-1520`)
    /// accepts only a prefixable cursor (`CanHavePrefixes`) or air — a
    /// non-prefixable cursor refuses the move outright. Then the three
    /// action-1 arms (`ItemSlot.cs:1019-1106`):
    /// - cursor stack 1 + held item + `IsNotTheSameAs` → swap (`:1020-1023`);
    /// - air cursor + held item → take it out (`:1044-1046`);
    /// - cursor stack 1 + empty slot → place it (`:1060-1077`);
    /// - cursor stack >1 + empty slot → clone ONE in (`:1078-1084`).
    /// Every arm that moves an item plays `SoundEngine.PlaySound(7)`.
    pub(crate) fn reforge_slot_click(&mut self) {
        // `ItemSlot.cs:1515-1520` — ctx 5 → action 1 only when the cursor is
        // prefixable or air; otherwise action -1 (the `:928-931` gate refuses).
        let cursor_prefixable =
            self.mouse_item.kind == 0 || crate::prefix::can_have_prefixes(self.mouse_item.kind);
        if !cursor_prefixable {
            return;
        }
        let moved = if self.mouse_item.count == 1
            && self.mouse_item.kind != 0
            && self.reforge_slot.kind != 0
        {
            // `:1020-1023` — swap only when the two are NOT the same
            // (`IsNotTheSameAs`, `Item.cs:49847-49854`: same type+stack but a
            // different prefix, or a different type/stack).
            let same = self.reforge_slot.kind == self.mouse_item.kind
                && self.reforge_slot.count == self.mouse_item.count
                && self.reforge_slot.prefix == self.mouse_item.prefix;
            if !same {
                std::mem::swap(&mut self.mouse_item, &mut self.reforge_slot);
                // `retainFavoriteOnMoveAt[5]` (`ItemSlot.cs:366`): `MouseItemSwap`
                // swaps the whole Item, so both sides' `favorited` travel with
                // the items (`:1227-1235`).
                std::mem::swap(&mut self.mouse_favorited, &mut self.reforge_favorite);
                true
            } else {
                false
            }
        } else if self.mouse_item.kind == 0 && self.reforge_slot.kind != 0 {
            // `:1044-1046` — air cursor takes the held item out.
            std::mem::swap(&mut self.mouse_item, &mut self.reforge_slot);
            std::mem::swap(&mut self.mouse_favorited, &mut self.reforge_favorite);
            true
        } else if self.mouse_item.kind != 0 && self.reforge_slot.kind == 0 {
            if self.mouse_item.count == 1 {
                // `:1060-1077` — a single item places whole.
                std::mem::swap(&mut self.mouse_item, &mut self.reforge_slot);
                std::mem::swap(&mut self.mouse_favorited, &mut self.reforge_favorite);
            } else {
                // `:1078-1084` — a stack clones ONE into the empty slot
                // (`inv[slot] = Main.mouseItem.Clone()`, `:1052`: the clone
                // copies `favorited`).
                self.reforge_slot = self.mouse_item;
                self.reforge_slot.count = 1;
                self.reforge_favorite = self.mouse_favorited;
                self.mouse_item.count -= 1;
            }
            true
        } else {
            false
        };
        if self.mouse_item.count == 0 {
            self.mouse_favorited = false;
        }
        if self.reforge_slot.count == 0 {
            self.reforge_favorite = false;
        }
        if moved {
            // W4-d79 — case-7 Grab: one `Next(-10, 11) * 0.01` pitch draw
            // (`LegacySoundPlayer.cs:725`) + the single-voice Stop/re-create
            // (`:718-722`), on the bare stream (`SoundEngine.PlaySound(7)`,
            // `ItemSlot.cs:1515-1520`'s ctx-5 — the reforge click runs outside
            // every SwapRandom block).
            self.audio
                .play_grab_sound(-1.0, -1.0, self.rngs.global());
        }
    }

    /// `Main.ReforgeItemInReforgeSlot` (`Main.cs:41902-41933`): the charge
    /// (`BuyItem`'s purse gate, `:41658`) precedes the roll; then the reset-to-
    /// defaults + `Prefix(-2)` — the port recomputes the stats from the
    /// kind's defaults, so the reset is the prefix-field write — and the
    /// top-tier 60-tick cooldown (`Main.cs:41907-41910`). The presentation
    /// tail (`Main.cs:41906-41932`) — the `BestReforge`/`Item37` sound and the
    /// top-tier particle spawns — runs AFTER the roll on the same shared
    /// `Main.rand` (`prefix::reforge_presentation_tail_fx` with the live
    /// `DustPool`; A01-0028/A01-0066: the two `RainbowRodHit` dust bursts and
    /// three `BestReforge` spawns run through `orchestrator_dust`)). Both the
    /// roll and the tail consume the bare-`Main.rand` stand-in
    /// (`NamedRngs::global`) — the menu path runs outside every swap
    /// (`S1-A-11` §4).
    /// `Main.DrawInventory`'s inline block (`Main.cs:41584-41591`): the
    /// charge reads the LATCHED `currentShoppingSettings.PriceAdjustment`
    /// (`:41591`), NOT a shop-open capture — the vanilla opens the menu
    /// through the Tinkerer's CHAT button (`NPCChatText_TinkererReforge`,
    /// `Main.cs:40022-40029`), so the talk latch is live. The port's
    /// collapsed entry (the #9 deviation — the menu auto-opens beside the
    /// shop, `world_sim/npcs.rs`) keeps the first press's talk latch: the
    /// re-click falls through `talk_to_npc` without re-latching
    /// (`Main.cs:43077`'s `talkNPC != i` gate), exactly the C# state the
    /// button reads.
    pub(crate) fn reforge_click(&mut self) {
        let Some(def) = crate::registry::get(self.reforge_slot.kind) else {
            return;
        };
        let cost = crate::shop::reforge_cost(
            crate::prefix::prefixed_stats(self.reforge_slot.kind, self.reforge_slot.prefix)
                .map(|s| s.value)
                .unwrap_or(def.value),
            self.reforge_slot.count.max(1),
            self.shopping_settings.price_adjustment,
            self.discount_available,
        );
        if self.reforge_cooldown > 0 || self.coins < cost {
            return;
        }
        self.coins -= cost;
        // `Prefix(-2)` draws `Main.rand` — the menu path runs outside every
        // swap, so the port's bare-`Main.rand` stand-in (`NamedRngs::global`,
        // `app/rng.rs`) feeds it.
        let kind = self.reforge_slot.kind;
        let (prefix, top_tier) = crate::prefix::reforge_roll(kind, self.rngs.global());
        self.reforge_slot.prefix = prefix;
        if top_tier {
            self.reforge_cooldown = 60; // `Main.cs:41910`
        }
        // `PopupText.NewText(...)` (`Main.cs:41906`, W4-g57): the new-prefix
        // reveal — the affix name floats up from the player's centre
        // (`Main.LocalPlayer.Center`), `noStack: true`. VISUAL only: the
        // spawn draws no `Main.rand` (`PopupText.cs:194-412`), so the i45
        // tail below keeps its exact draw order. The `showItemText` gate
        // (`PopupText.cs:196-199`) rides `settings.pickup_text`; the
        // `Main.netMode == 2` early return (`PopupText.cs:204-207`) belongs
        // to the dedicated server only (`Main.cs:6734-6737`, `dedServ`),
        // which the port never runs — the Host & Play game process is a
        // netMode 1 client (`Main.cs:53415` StartTcpClient -> `Netplay.cs:707`),
        // so the listen-server Host spawns the reveal popup too (c0209).
        if self.settings.pickup_text {
            let name = crate::lang::prefixed_item_name(kind, prefix);
            let stack = self.reforge_slot.count.max(1) as i32;
            let display = crate::popup_text::display_text(&name, stack);
            let text_size = [
                crate::ui::text::ui_font_width(&self.lookups, &display, 1.0)
                    .unwrap_or(display.chars().count() as f32 * 8.0),
                crate::ui::text::ui_font_text_height(&self.lookups, &display, 1.0)
                    .unwrap_or(8.0),
            ];
            let (cx, cy) = self
                .player
                .as_ref()
                .map(|p| p.center())
                .unwrap_or((0.0, 0.0));
            let rare = crate::prefix::prefixed_stats(kind, prefix)
                .map(|s| s.rare)
                .unwrap_or(0);
            crate::popup_text::spawn_reforge(
                &mut self.popup_texts,
                top_tier,
                &name,
                stack,
                [cx, cy],
                crate::popup_text::popup_rarity_color(rare),
                rare == -13, // `PrepareEffects` (`PopupText.cs:397-400`)
                crate::registry::expert(kind), // `PrepareEffects` (`PopupText.cs:401`)
                text_size,
                self.world.height as f32 * 16.0, // `Main.bottomWorld`
            );
        }
        // The presentation tail (`Main.cs:41906-41932`): the sound + the
        // top-tier particle spawns, in the C#'s order on the same global
        // stream (the roll's draws are already consumed above). A01-0028/
        // A01-0066: the two RainbowRodHit spawns + three BestReforge spawns run
        // against the live `DustPool` (`orchestrator_dust::rainbow_rod_hit` /
        // `best_reforge`), anchored at `LocalPlayer.MountedCenter + (0, -16 *
        // gravDir)` (`Main.cs:43011-43023`), so their dust lands in the world
        // pool and `Dust.NewDust`'s cull / pressure bands see live occupancy.
        let (mounted_center, grav_dir) = self
            .player
            .as_ref()
            .map(|p| {
                let (cx, cy) = p.mounted_center();
                (Vec2::new(cx, cy), p.grav_dir)
            })
            .unwrap_or((Vec2::ZERO, 1.0));
        let ctx = self.spawn_ctx();
        let mut fx = crate::prefix::ReforgeTailFx {
            dust: &mut self.dust,
            ctx: &ctx,
            world: &self.world,
            mounted_center,
            grav_dir,
        };
        crate::prefix::reforge_presentation_tail_fx(
            top_tier,
            self.rngs.global(),
            &mut self.audio,
            Some(&mut fx),
        );
    }

    /// `StartDayImmediately`/`StartNightImmediately`/`SetNoon`/`SetMidnight`
    /// (`CreativePowers.cs:769-860`): their `UsePower` calls
    /// `Main.SkipToTime(time, isDayTime)` (`Main.cs:65178-65197`), which loops
    /// `UpdateTime_StartNight`/`UpdateTime_StartDay` until the day flag flips —
    /// so every boundary side effect lands (moon phase, the blood/eclipse
    /// rolls and clears, the angler swap, the party/lantern pair, the dawn
    /// season checks) — then sets `Main.time`. The gate is `netMode != 1`
    /// (`CreativePowers.cs:782`/`:807`/`:832`/`:857`); the clock helper owns
    /// the shared boundary halves.
    pub(crate) fn set_time_of_day(&mut self, id: crate::creative::PowerId) -> bool {
        let Some((day, time)) = self.creative_powers.button_target(id) else {
            return false;
        };
        if self.is_client() {
            return false;
        }
        crate::world_sim::clock::skip_to_time(self, day, time);
        true
    }

    /// `ItemSlot.ToggleFavorited` (`ItemSlot.cs:873-877`): flip the slot's
    /// favorite + `PlaySound(12)`. Returns the legacy sound id (12) so the
    /// caller plays it and the tests pin it (the `chest::toggle_open`
    /// precedent — no audio capture seam), 0 when the guard refuses. The
    /// key space is the vanilla inventory numbering — grid `0..50`, coins
    /// `50..54`, ammo `54..58` (`crate::inv::coin_slot_index` /
    /// `ammo_slot_index`), i.e. `canFavoriteAt`'s contexts 0/1/2
    /// (`ItemSlot.cs:386-389`).
    pub(crate) fn toggle_favorite(&mut self, idx: usize) -> u32 {
        if idx >= crate::inv::INV_SLOTS {
            return 0;
        }
        if let Some(pos) = self.favorite_slots.iter().position(|&i| i == idx) {
            self.favorite_slots.remove(pos);
        } else {
            self.favorite_slots.push(idx);
        }
        12
    }

    /// `Main.PendingPlayer`'s favourites on the front end
    /// (`UICharacterSelect.cs:110`): a card's `.plr` bitfield hydrates the
    /// live slots when the character is played (BUG-03). The bits are the
    /// `Item.favorited` flags (`Player.cs:55549-55552` write /
    /// `:56082-56087` read) in slot order.
    pub(crate) fn hydrate_favorites(&mut self, bits: u64) {
        let mut slots = Vec::new();
        for i in 0..crate::inv::INV_SLOTS {
            if bits & (1 << i) != 0 {
                slots.push(i);
            }
        }
        self.favorite_slots = slots;
    }

    /// The save-side mirror of [`Self::hydrate_favorites`]: the live
    /// `favorite_slots` flattened into the `.plr` bitfield
    /// (`Player.cs:55549-55552`).
    pub(crate) fn favorite_bits(&self) -> u64 {
        let mut bits = 0u64;
        for &i in &self.favorite_slots {
            if i < crate::inv::INV_SLOTS {
                bits |= 1 << i;
            }
        }
        bits
    }

    pub(crate) fn is_favorite(&self, idx: usize) -> bool {
        self.favorite_slots.contains(&idx)
    }

    /// A09-0001 — apply a read `.plr` to the live App state: the
    /// character-load half of `App::new` (`Main.SelectPlayer` →
    /// `data.SetAsActive()` → `Main.player[Main.myPlayer] = Player`,
    /// `Main.cs:68049-68057`, `PlayerFileData.cs:62-66`), reusable outside a
    /// world rebuild. A pure Multiplayer Join never runs `App::new`, so the
    /// boot-default body (starter kit, 100 HP) and its join burst must be
    /// replaced by the chosen card's character before `client_send_identity`
    /// (`MessageBuffer.cs:264-282` sends that loaded Player).
    pub(crate) fn apply_loaded_character(&mut self, file: &crate::player_file::PlayerFile) {
        if let Some(p) = self.player.as_mut() {
            p.hydrate_from_file(file);
            apply_file_loadouts(p, file);
            apply_file_banks(p, file);
        }
        for (slot, &(kind, stack, prefix)) in self.inventory.iter_mut().zip(file.inventory.iter()) {
            *slot = plr_inventory_slot(kind, stack, prefix);
        }
        // `SetPlayerDataToOutOfClassFields` (`Player.cs:55711-55736`): the four
        // `.plr` temp slots restore the live out-of-class slots (`Main.mouseItem`,
        // `CreativeMenu` slot 0 / `journey.sacrifice`, `Main.guideItem`,
        // `Main.reforgeItem`), so a Multiplayer Join / CharPlay hydration matches
        // `App::new` and the next save does not erase the saved items.
        let temp = |i: usize| {
            file.temp_slots[i].map_or(EMPTY_SLOT, |(k, c, p)| plr_inventory_slot(k, c, p))
        };
        self.mouse_item = temp(0);
        self.mouse_favorited = false;
        self.journey.sacrifice = temp(1);
        self.guide_item = temp(2);
        self.reforge_slot = temp(3);
        self.reforge_favorite = false;
        let mut file_share_flags = 0u32;
        for (i, (slot, &(kind, prefix, favorited))) in self
            .equip
            .armor
            .iter_mut()
            .zip(file.armor.iter())
            .enumerate()
        {
            *slot = plr_inventory_slot(kind, 1, prefix);
            if favorited {
                file_share_flags |= 1u32 << i;
            }
        }
        for (j, (slot, &(kind, prefix, favorited))) in self
            .equip
            .dye
            .iter_mut()
            .zip(file.dye.iter())
            .enumerate()
        {
            *slot = plr_inventory_slot(kind, 1, prefix);
            if favorited {
                file_share_flags |= 1u32 << (crate::inv::ARMOR + j);
            }
        }
        self.equip_share_flags = file_share_flags;
        for (i, &(kind, prefix, dye_kind, dye_prefix)) in file.misc.iter().enumerate() {
            self.equip.misc_equips[i] = plr_inventory_slot(kind, 1, prefix);
            self.equip.misc_dyes[i] = plr_inventory_slot(dye_kind, 1, dye_prefix);
        }
        for (k, &(kind, stack, prefix)) in file
            .inventory
            .iter()
            .skip(INV)
            .take(inv::COINS)
            .enumerate()
        {
            self.equip.coins[k] = plr_inventory_slot(kind, stack, prefix);
        }
        for (k, &(kind, stack, prefix)) in file
            .inventory
            .iter()
            .skip(INV + inv::COINS)
            .take(inv::AMMO)
            .enumerate()
        {
            self.equip.ammo[k] = plr_inventory_slot(kind, stack, prefix);
        }
        // `FixLoadedData_EliminiateDuplicateAccessories` (`Player.cs:56524-56542`):
        // a duplicate accessory in armor[3..10] turns to air.
        for i in 3..10 {
            if self.equip.armor[i].kind == 0 {
                continue;
            }
            for j in i + 1..10 {
                if self.equip.armor[j].kind == self.equip.armor[i].kind {
                    self.equip.armor[j] = crate::item::EMPTY_SLOT;
                }
            }
        }
        // c2294: the aggregate purse mirrors the file's coin stacks
        // (`Player.cs:56067-56090` loads inventory slots 50-53).
        self.coins = file
            .inventory
            .iter()
            .skip(INV)
            .take(inv::COINS)
            .map(|&(kind, stack, _)| {
                u16::try_from(kind).map_or(0, |k| {
                    registry::coin_value(k).saturating_mul(stack.max(0) as u64)
                })
            })
            .sum();
        self.hydrate_favorites(file.inv_favorites);
        self.research.load_pairs(&file.research);
        self.player_name = file.name.clone();
        self.play_time_base_ticks = file.play_time_ticks;
        // A09-0009/A09-0010 — this hydrated body IS the active card's Player
        // (`SetAsActive`); remember which `.plr` it came from.
        self.loaded_player_path = self.play_player.clone();
        self.creative_powers.set(
            crate::creative::PowerId::Godmode,
            crate::creative::PowerState::Toggle(file.powers.godmode),
        );
        self.creative_powers.set(
            crate::creative::PowerId::FarPlacementRange,
            crate::creative::PowerState::Toggle(file.powers.far_placement),
        );
        self.creative_powers.set(
            crate::creative::PowerId::SpawnRate,
            crate::creative::PowerState::Slider(file.powers.spawn_rate),
        );
        self.journey.spawn_rate_cache = file.powers.spawn_rate;
        if let Some(draft) = self.session_draft.as_mut() {
            draft.difficulty = file.difficulty;
        }
    }

    /// `ItemSlot.MouseItemSwap` (`ItemSlot.cs:1255-1263`) at context 6 — the
    /// plain held/trash swap. The retain table has no context 6, so the C#
    /// clears both favorites here (`:1258-1261`); the port's slot-positional
    /// favorites have nothing to clear (the trash slot is not favoritable and
    /// a held favorite is unrepresentable — the v1 model, Phase 5's ANALYSIS
    /// entry). **No favorited-held guard exists in the C# swap** — favorited
    /// held items CAN be trashed; the can't-drop rule lives in
    /// `DropSelectedItem` (`Player.cs:5170-5184`), the sell/drop pass's seam.
    pub(crate) fn trash_swap(&mut self) {
        std::mem::swap(&mut self.equip.trash, &mut self.mouse_item);
        // Context 6 is not in `retainFavoriteOnMoveAt` (`ItemSlot.cs:362-366`):
        // `MouseItemSwap` clears both items' `favorited` (`:1230-1234`).
        self.mouse_favorited = false;
    }

    /// `Player.SetTalkNPC` (`Player.cs:4375-4404`): the latch write plus
    /// the `currentShoppingSettings` refresh — `-1` resets to `NotInShop`
    /// (`:4383-4386`), a live index runs `ShopHelper.GetShoppingSettings`
    /// (`:4389`). The ≤0.82 achievement (`:4391-4394`,
    /// `AchievementsHelper.HandleSpecialEvent(this, 20)` → the
    /// `TALK_TO_NPC_AT_MAX_HAPPINESS` "Do" row, `AchievementsHelper.cs:
    /// 355-357`) fires here on the LATCHED adjustment; the bestiary chat
    /// tracker (`:4381`) rides its own lane. The portrait arm (`:4395-
    /// 4403`): `npcChatPortrait = null`, then a live NPC with an
    /// `NPCID.Sets.NPCPortraits` row takes the provider + hops
    /// (`DoNPCPortraitHop`, `Main.cs:40675-40678`). The provider/draw stay
    /// deferred (no portrait system); the hop counter ports — every ported
    /// town kind carries a portrait row (`NPCID.cs:5894-6100`: 22/19/54/
    /// 38/20/207/107/588/124/17/18/227/208/229/663/142/453/178/353/550/
    /// 441/368/160/228/108/633/680/678-684/670/638/637/656 + the pets),
    /// so the `TryGetValue` gate is always-true for the ported roster.
    pub(crate) fn set_talk_npc(&mut self, idx: Option<usize>) {
        self.talk_npc = idx;
        // `Player.cs:4367-4370`: `if (Main.netMode != 1 && nPC != null)
        // Main.BestiaryTracker.Chats.RegisterChatStartWith(nPC)`
        // (`NPCWasChatWithTracker.cs:21-30`: add the credit; on the
        // first-time edge the 100 % grant and, on the host (`netMode == 2`),
        // the `NetBestiaryModule` Chat broadcast). The remote-player leg is
        // `net_apply::host_talk_npc`; this is the local player's.
        if !self.is_client() {
            let chat_entry = idx
                .and_then(|i| self.npcs.get(i))
                .and_then(|n| crate::bestiary::try_entry_for_npc(n.kind, n.slime));
            if let Some(entry) = chat_entry {
                let newly = !self.bestiary.was_chat_with(entry.credit_id);
                self.bestiary.set_was_chat_with_directly(entry.credit_id);
                if newly {
                    let _ = self.try_grant_bestiary_100_net();
                    let body = crate::app::netmodules::ModuleBody::encode(
                        &crate::app::netmodules::BestiaryKill {
                            kind: 2,
                            npc_net_id: entry.net_id as i16,
                            kill_count: 0,
                        },
                    );
                    self.send_module(crate::app::netmodules::module_id::BESTIARY, &body);
                }
            }
        }
        self.shopping_settings = match idx {
            None => {
                // `Player.cs:4383-4386`: NotInShop — BOTH latches reset
                // (research/68 §6: the seam subsumes f37's manual
                // `shop_mood = 1.0` close writes).
                self.shop_mood = 1.0;
                crate::happiness::ShoppingSettings::default()
            }
            Some(i) => {
                let pc = self.player.as_ref().map(|p| p.center()).unwrap_or((0.0, 0.0));
                // `Main.raining` is the LIVE latch (`Rain.is_raining`); the
                // world field is only the save-time mirror.
                let raining = self.rain.is_raining();
                // The Princess head draws the bare `Main.rand` stand-in
                // (`NamedRngs::global()`) — the talk-open call chain runs
                // outside every SwapRandom stage (`Main.cs:43081`).
                let settings = crate::happiness::shopping_settings(
                    &self.world,
                    &self.npcs,
                    &self.npcs[i],
                    pc,
                    raining,
                    self.rngs.global(),
                );
                // f37's capture mirror (research/68 §4/§6 both-fields
                // resolution): `shop_mood` stays honest for any f37-side
                // reader; the transaction halves read the settings latch.
                self.shop_mood = settings.price_adjustment;
                settings
            }
        };
        // `Player.cs:4391-4394`: `nPC != null && nPC.type >= 0 &&
        // !NPCID.Sets.BoundTownNPCs[nPC.type] && !nPC.homeless &&
        // PriceAdjustment <= 0.82f` → HandleSpecialEvent(20). The bound set
        // (`NPCID.cs:10441`: 105/123/106/685-687/354/376/579/589) — the
        // port ships six of them; homelessness is `npc.homeless` alone
        // (A09-0060, `Player.cs:4379`).
        if let Some(i) = idx {
            let n = &self.npcs[i];
            let bound = matches!(
                n.kind,
                crate::npc::NpcKind::BoundGoblin
                    | crate::npc::NpcKind::BoundWizard
                    | crate::npc::NpcKind::BoundMechanic
                    | crate::npc::NpcKind::WebbedStylist
                    | crate::npc::NpcKind::SleepingAngler
                    | crate::npc::NpcKind::SleepingGolfer
            );
            if !bound
                && !n.homeless
                && self.shopping_settings.price_adjustment <= 0.82
            {
                let _ = self.achievements.complete_row_condition(
                    "TALK_TO_NPC_AT_MAX_HAPPINESS",
                    "Do",
                );
            }
        }
        // `:4395-4403` — the local-player portrait arm: the provider
        // clears on EVERY call (the close too); a live portrait-row NPC
        // re-arms it and hops. The provider is unported (no portrait
        // system); the hop counter resets here for a live talk.
        if idx.is_some() {
            crate::ui::npc_chat::do_npc_portrait_hop(self);
        }
    }

    /// `Main.SetNPCShopIndex(-1)`'s equivalent. The reforge menu force-
    /// closes with the shop (`Main.cs:41574-41578`'s talk/chest change
    /// `dropItemCheck`); the slot item returns to the inventory through
    /// `Player.GetOrDropItem` (`Player.cs:7193-7200`, `GetItemSettings.
    /// ReturnItemFromSlot`): the pickup stack first, and the OVERFLOW spawns
    /// a world drop at the player's centre with the prefix preserved
    /// (`Item.RequestNewItem(..., item2.prefix, ...)`, `:7198`) — the old
    /// port silently destroyed the item when the inventory was full.
    /// `Main.UpdateOldNPCShop` (`Main.cs:18204-18211`) clears the sellback
    /// memo on the index change — the close is one.
    pub(crate) fn close_shop(&mut self) {
        self.shop_npc = None;
        self.shop_index = 0;
        self.shop_stock.clear();
        self.shop_sellback.clear();
        self.shop_mood = 1.0;
        self.in_reforge_menu = false;
        self.return_reforge_slot();
        // W4-f37 — `Main.DrawHairWindow`'s force-close gate (`:44858-44862`):
        // `npcShop != 0` cancels the window. The port's shop-close is the
        // same seam (the reforge menu's force-close rides it too).
        crate::hair_window::cancel(self, false);
    }

    /// `Player.GetItem`'s grid/coin/ammo portion over the port's split carry
    /// storage (G1-7): fills what fits and returns the leftover to drop.
    pub(crate) fn fill_pickup(&mut self, kind: u16, prefix: u16, count: u32) -> u32 {
        self.fill_pickup_favorited(kind, prefix, count, false)
    }

    /// A09-0061: `Player.GetItem` with the incoming item's `favorited` flag
    /// (`Player.cs:39764-39783`, `:39951`): a favorited incoming item scans the
    /// empty slots forward and records its destination in `favorite_slots`.
    pub(crate) fn fill_pickup_favorited(
        &mut self,
        kind: u16,
        prefix: u16,
        count: u32,
        favorited: bool,
    ) -> u32 {
        // The occupied-merge arm gates on the DESTINATION slot's favourite
        // (`Player.CanItemSlotAcceptPickup`, `Player.cs:39615-39618`): clone
        // the positional set so the closure does not hold `&self` while the
        // inventory fields are borrowed mutably.
        let favorite_slots = self.favorite_slots.clone();
        crate::item::fill_pickup_with_favorite(
            &mut self.inventory,
            &mut self.equip.coins,
            &mut self.equip.ammo,
            kind,
            prefix,
            count,
            favorited,
            |i| favorite_slots.contains(&i),
            Some(&mut self.favorite_slots),
        )
    }

    /// `Player.dropItemCheck`'s reforge arm (`Player.cs:5123-5127`): with the
    /// menu closed, `GetOrDropItem(Main.reforgeItem, ReturnItemFromSlot)`
    /// returns the slot item to the inventory (the pickup stack first) and
    /// clears it; the OVERFLOW spawns a world drop at the player's centre
    /// with the prefix preserved (`Player.cs:7196-7199`, `Item.RequestNewItem`
    /// keeps the rolled prefix — `Item.NewItem`'s `Prefix(exact)` applies it
    /// directly, `Item.cs:49730`, no fresh roll). Shared by `close_shop` and
    /// the inventory-close chain (`Main.cs:45676-45683`).
    pub(crate) fn return_reforge_slot(&mut self) {
        if self.reforge_slot.count > 0 {
            let it = self.reforge_slot;
            // G1-7: `GetItem` over the grid/coin/ammo rows; only the
            // leftover goes to the world (the C# `GetOrDropItem` shape).
            // A09-0061: `inventory[i] = returnItem` (`Player.cs:39951`)
            // keeps the reforge slot's favorited bit.
            let favorited = self.reforge_favorite;
            // A09-0243: `ReturnItemFromSlot` is NOT NoSound
            // (`GetItemSettings.cs:17`): every accepted fill site plays the
            // Grab/Coin chime (`Player.cs:39879-39881`) on the bare-`Main.rand`
            // global stream (the close runs from click/talk handlers outside
            // every `SwapRandom`), and `inventory[i] = returnItem` keeps the
            // favorite bit (`:39951`).
            let pending = self.fill_pickup_cues_favorited(it.kind, it.prefix, it.count, favorited);
            self.reforge_slot = EMPTY_SLOT;
            self.reforge_favorite = false;
            if pending > 0 {
                // `Player.GetOrDropItem` (`Player.cs:7180-7186`) →
                // `Item.RequestNewItem(..., Center, ..., ReserveForLocalPlayer)`
                // → `Item.NewItem` (`Item.cs:41928-41952`): the shared seam
                // draws the TWO integer velocities on the 0.1 lattice (the
                // `ItemNoGravity` arm included), places the box at
                // `centre - SIZE/2` and sets `age_ticks` to
                // `OverflowProtectionTimeOffset`; the carried prefix draws
                // nothing. The overflow runs on the bare-`Main.rand` stand-in
                // (the close runs from the click/talk handlers outside every
                // swap, S1-A-11 §4).
                let (cx, cy) = self
                    .player
                    .as_ref()
                    .map(|p| p.center())
                    .unwrap_or((0.0, 0.0));
                // A09-0062 / `Item.cs:41949-41952`: `ReserveForLocalPlayer`
                // sets `enemyGrabDelayTime = WorldItem.DefaultGrabDelay` on the
                // slot `PickAnItemSlotToSpawnItemOn` actually returned — the
                // shared overflow helper applies it to the returned index
                // (including the 400-slot pool's overflow slot 400).
                crate::world_sim::items::spawn_inventory_overflow_drop(
                    &mut self.items,
                    self.rngs.global(),
                    it.kind,
                    pending,
                    Vec2::new(cx, cy),
                    it.prefix,
                );
            }
        }
    }

    /// The reforge menu's per-frame head (`Main.DrawInventory`'s inline block,
    /// `Main.cs:42650-42671`): the hover-scale animation and the unhovered
    /// cooldown clear, then the force-close gate, then the hover latch update.
    /// Runs every frame the menu is open (the C# block sits in `DrawInventory`,
    /// which runs whenever `playerInventory`). The scale/cooldown step reads
    /// the STORED previous-frame `mouse_reforge` latch (`Main.cs:42652-42666`)
    /// and runs before the force-close gate and regardless of the slot kind;
    /// the hover latch is then resolved from the button hit box
    /// (`:42735-42760`, only while `reforgeItem.type > 0`): the scale ramps
    /// +0.02/frame toward 1 while hovered, −0.02 toward 1 while not
    /// (`:42654-42665`), and an unhovered button clears the cooldown
    /// (`:42661`). The force-close (`:42667-42671`) fires when a chest opens,
    /// the shop is open, the talk latch cleared (`talk_npc.is_none()`, the
    /// C#'s `talkNPC == -1`) or the guide crafting menu is open
    /// (`in_guide_craft_menu`, not `crafting_open`, which is
    /// `NewCraftingUI.Visible`).
    pub(crate) fn update_reforge_menu(&mut self) {
        if !self.in_reforge_menu {
            return;
        }
        // `Main.cs:42652-42666` — the scale/cooldown step runs FIRST, from the
        // PREVIOUS frame's `mouseReforge` latch, every frame `InReforgeMenu`
        // holds (the empty-slot `else { text = Lang.inter[20] }` at `:42762`
        // skips only the hover-arm below, not this step).
        if self.mouse_reforge {
            if self.reforge_scale < 1.0 {
                self.reforge_scale += 0.02;
            }
        } else {
            self.reforge_cooldown = 0; // `:42661`
            if self.reforge_scale > 1.0 {
                self.reforge_scale -= 0.02;
            }
        }
        // `:42667-42671` — the force-close gate. The C# closes on
        // `chest != -1 || npcShop != 0 || talkNPC == -1 || InGuideCraftMenu`.
        // `Main.OpenShop` (`Main.cs:41539-41547`) never sets `InReforgeMenu`,
        // so an open shop (`npcShop != 0` -> `shop_npc.is_some()`) closes the
        // reforge menu and returns its item (`dropItemCheck`). A container
        // opening (`open_container`) also force-closes, the C#'s `chest != -1`.
        // `Main.InGuideCraftMenu` is the Guide's reverse-craft menu (the port's
        // `App.in_guide_craft_menu`, `Main.cs:1941`), which also force-closes
        // the reforge menu. The talk latch clearing (`talkNPC == -1` ->
        // `talk_npc.is_none()`, A09-0063) also force-closes: the menu opens
        // from the Tinkerer's chat interaction, so `SetTalkNPC(-1)`
        // (Escape/ToggleInv, NPC despawn remap, buff-120 reset) must return
        // the slot item instead of leaving it locked in the open menu. The
        // modern crafting panel is NOT part of this
        // gate (`NewCraftingUI.Visible` is drawn independently, `Main.cs:42800`,
        // and the port's `crafting_open` is `NewCraftingUI.Visible`).
        let force_close = self.open_container() != crate::bank::CHEST_CLOSED
            || self.shop_npc.is_some()
            || self.talk_npc.is_none() // `Main.cs:42667` `talkNPC == -1`
            || self.in_guide_craft_menu;
        if force_close {
            self.in_reforge_menu = false;
            // C# `:42667-42671` never resets `mouseReforge` here — the latch is
            // only cleared in the unhovered hover arm (`:42757-42760`).
            self.return_reforge_slot(); // `dropItemCheck` (`Player.cs:5123-5127`)
            return; // the C#'s `else` arm (`:42672`) is skipped
        }
        // `:42735-42760` — the hover latch update runs only while the reforge
        // slot holds an item (`if (Main.reforgeItem.type > 0)`, `:42761`). The
        // empty slot leaves `Main.mouseReforge` untouched (`else { text =
        // Lang.inter[20] }`, `:42762-42765`), so a re-hover after removing the
        // item must not replay the sound 12.
        if self.reforge_slot.kind > 0 {
            // `:42735`: `num64` includes `!PlayerInput.IgnoreMouseInterface`.
            let hovered = !self.ignoring_mouse_interface()
                && crate::ui::inventory::reforge_button_hit(self.hud_pointer());
            if hovered && !self.mouse_reforge {
                crate::chest::play_menu_sound(self, 12); // `:42746-42749`
            }
            self.mouse_reforge = hovered;
        }
    }

    /// `Main.GetNurseHealCost` (`Main.cs:41122-41170`): the missing life
    /// (`statLifeMax2 - statLife` — the EFFECTIVE max, Lifeforce included)
    /// plus the removable debuffs x100 — a slot counts when
    /// `Main.debuff[b] && buffTime > 60 && !NurseCannotRemoveDebuff[b]` —
    /// then the boss-progression ladder, the discount and the happiness
    /// adjustment. The adjustment reads the LATCHED `currentShoppingSettings.
    /// PriceAdjustment` (`:41169`) — the talk-open latch (`Player.SetTalkNPC`,
    /// `Player.cs:4389`, the `Main.cs:42939`→`:43081` chain), NOT a fresh
    /// mood pass: mood changes between the talk and the heal do not change
    /// the price. Draw-free — the Princess head drew at the LATCH site on
    /// `NamedRngs::global()` (and the Nurse is never the Princess). The
    /// expert x2 (`Main.cs:41161-41164`) rides [`App::expert_mode`].
    /// (f37's `shop_mood` latch mirrors the same value — research/68 §6's
    /// both-fields resolution; research/241 Hunk 4 names this read.)
    pub(crate) fn nurse_heal_cost(&self) -> i32 {
        let Some(player) = self.player.as_ref() else {
            return 0;
        };
        let missing = player.stat_life_max2 - player.hp;
        let debuffs = player.remountable_debuff_count();
        let w = &self.world;
        nurse_heal_cost_for(
            missing,
            debuffs,
            self.shopping_settings.price_adjustment, // `Main.cs:41169` (research/241 Hunk 4)
            &NurseCostFlags {
                downed_golem: w.downed_golem,
                downed_plant_boss: w.downed_plant_boss,
                downed_mech_any: w.downed_mech_boss_any(),
                hard_mode: w.hard_mode,
                downed_boss3_or_queen_bee: w.downed_skeletron || w.downed_queen_bee,
                downed_boss2: w.downed_eow,
                downed_boss1: w.downed_eoc,
                discount_available: self.discount_available,
                expert_mode: self.expert_mode(), // `Main.cs:41161-41164`
            },
        )
    }

    /// `Main.NPCChatText_DoNurseHeal` (`Main.cs:41172-41247`): the paid
    /// heal — `BuyItem(healCost)` → the HealEffect text + the pre-heal
    /// life-band dialog (227/228/229/230), the life to full, the removable
    /// debuffs cleared. The refused heal answers one of 52/53/54
    /// (`Next(3)`); nothing-to-heal answers 55/56/57 (`Next(3)`, or
    /// `Next(1, 3)` while ChildSafety is ON — the blood line 55 drops).
    /// Returns false when the purse is short or there is nothing to heal.
    /// The C# takes no NPC index — the cost rides the latched settings of
    /// whoever is talked to (`NurseHeal.Interact`, `NPCInteractions.cs:
    /// 258-261`; f37's `nurse_idx` param dropped at batch-L, the g58
    /// signature wins). The sound-12 head + the Item4 success cue are
    /// W4-g21's (its `nurse_heal` hunk); the portrait hop (`:41246`) is
    /// g58's.
    pub(crate) fn nurse_heal(&mut self) -> bool {
        // `Main.cs:41174` — `NPCChatText_DoNurseHeal` plays sound 12 FIRST,
        // before the `healCost > 0` / `BuyItem` gates (the port's collapse
        // runs the cost gate inside; the cue plays on the button press).
        crate::chest::play_menu_sound(self, 12);
        let cost = self.nurse_heal_cost();
        if cost <= 0 {
            // `:41226-41245` — nothing to heal. The `Next(3)` draws FIRST,
            // then the ChildSafety arm RE-DRAWS `Next(1, 3)` (both draws
            // spend the stream — the C# does not reuse the first roll).
            let mut roll = self.rngs.global().next_max(3);
            if !self.dust.child_safety.disabled {
                roll = self.rngs.global().next_range(1, 3);
            }
            self.npc_chat_text = crate::lang::dialog(55 + roll);
            return false;
        }
        if self.coins < cost as u64 {
            // `:41209-41224` — `BuyItem` refused: one of the three
            // "can't afford" lines (`Next(3)` → 52/53/54).
            let roll = self.rngs.global().next_max(3);
            self.npc_chat_text = crate::lang::dialog(52 + roll);
            return false;
        }
        let Some(player) = self.player.as_mut() else {
            return false;
        };
        // `:41181` — `HealEffect(statLifeMax2 - statLife)` BEFORE the life
        // fills: the text carries the missing amount. The click runs
        // outside every swap — the jitter draws ride the global stand-in.
        let missing = player.stat_life_max2 - player.hp;
        // `:41182-41197` — the dialog band reads the PRE-heal life against
        // the EFFECTIVE `statLifeMax2`: the `(double)` compares are exact
        // f64 promotions of the i32 pair.
        let life = player.hp as f64;
        let max = player.stat_life_max2 as f64;
        let line = if life < max * 0.25 {
            227
        } else if life < max * 0.5 {
            228
        } else if life < max * 0.75 {
            229
        } else {
            230
        };
        player.hp = player.stat_life_max2;
        // The removable debuffs clear (`DoNurseHeal`'s removal block,
        // `Main.cs:41199-41207`: `Main.debuff[b] && buffTime > 0 &&
        // !NurseCannotRemoveDebuff[b]`).
        player.clear_nurse_removable_debuffs();
        self.coins -= cost as u64;
        // `AchievementsHelper.HandleNurseService(healCost)` (`Main.cs:41179`,
        // `AchievementsHelper.cs:407-410`): the paid amount rides
        // FREQUENT_FLYER's `Pay` float, i.e. `BuyItem` succeeded.
        let _ = self.achievements.notify_custom_float("Pay", cost as f32);
        // `SoundEngine.PlaySound(SoundID.Item4)` (`Main.cs:41180`) — the
        // coins cue AFTER `HandleNurseService`, BEFORE `HealEffect`
        // (`:41181`). The legacy `PlaySound(SoundID)` façade
        // (`SoundEngine.cs:93-99`) draws the `GetRandomPitch` NextFloat on
        // the audio-only `sound_style_random` and case 2's ONE
        // `Next(-6,7)` pitch roll on the bare-`Main.rand` stand-in (the
        // click runs outside every swap, the S1-A-11 §4 convention), so it
        // must consume the shared stream BEFORE the three CombatText draws.
        if let Some(idx) = crate::soundid::SOUND_STYLES
            .iter()
            .position(|s| s.name == "Item4")
        {
            let mut rng = self.rngs.global().clone();
            self.audio
                .play_use_sound(idx as u16, -1.0, -1.0, 0.0, &mut rng);
            *self.rngs.global() = rng;
        }
        // The helper takes `&mut App` + the caller's stream, so the global
        // stream is parked for the call and put back (the stream order is
        // unchanged: the three CombatText jitters draw in sequence, after
        // the Item4 pitch above).
        let mut heal_rng =
            std::mem::replace(self.rngs.global(), tr_core::UnifiedRandom::default());
        crate::potions::spawn_heal_text_with(self, missing, &mut heal_rng);
        *self.rngs.global() = heal_rng;
        // A09-0064 — `Player.HealEffect`'s client broadcast (`Player.cs:4514-
        // 4517`): `broadcast && Main.netMode == 1 && whoAmI == Main.myPlayer`
        // queues one `35 PlayerHeal` with the missing-life amount (the
        // netglue outbox drain sends it; SP and the host send nothing).
        // Mirrors the item pickup's `HealEffect` seam.
        let net_mode = crate::bug_net::role_net_mode(&self.net);
        crate::app::net_player_sync::heal_effect(
            missing,
            true,
            net_mode,
            &mut self.net_player_outbox,
        );
        self.npc_chat_text = crate::lang::dialog(line);
        true
    }

    /// The `OnAchievementCompleted` subscribers (`AchievementManager.cs:39`,
    /// fired from `AchievementCompleted` `:200-207`), drained once per frame
    /// after the update branch:
    ///
    /// - `InGameNotificationsTracker.AddCompleted`
    ///   (`UI/InGameNotificationsTracker.cs:75-81`): the unlock popup, behind
    ///   the `Main.netMode != 2` gate. That gate belongs to the dedicated
    ///   server process; the port never runs one (`Main.dedServ` is always
    ///   false, the c0209 convention), and its `NetRole::Host` folds the
    ///   Host & Play listen server with the local netMode 1 player, so the
    ///   popup always appends here.
    /// - `AchievementInitializer.OnAchievementCompleted`
    ///   (`Initializers/AchievementInitializer.cs:728-735`): the
    ///   `Achievements.Completed` chat line with the `[a:NAME]` tag
    ///   (`AchievementTagHandler.GenerateTag`) through `Main.NewText` (white,
    ///   `PlaySound(12)` — the port's `Menu_Tick` cue), then the tracked
    ///   `SoundID.AchievementComplete` when no instance is already playing
    ///   (`SoundEngine.FindActiveSound`'s guard).
    pub(crate) fn drain_achievement_completions(&mut self) {
        let completed = self.achievements.take_completed_events();
        if completed.is_empty() {
            return;
        }
        // `Main.netMode != 2` (`InGameNotificationsTracker.cs:77`): in C# the
        // gate suppresses the popup only in the dedicated server process; the
        // Host & Play game process is a netMode 1 client (`Main.cs:53415`
        // StartTcpClient -> `Netplay.cs:707`). The port never runs a dedicated
        // server (c0209), so the popup always appends, listen host included.
        for name in completed {
            let icon = achievements::AchievementManager::icon_index(name).unwrap_or(0);
            let title = crate::lang::text(&ui::achievements::name_key(name));
            self.notifications.add_completed(name, icon, title);
            // `Main.NewText(Language.GetTextValue("Achievements.Completed",
            // AchievementTagHandler.GenerateTag(achievement)))` (`:730`).
            let tag = format!("[a:{name}]");
            let line = crate::lang::text_args("Achievements.Completed", &[tag]);
            self.chat.new_text(line, [255, 255, 255]);
            // `Main.NewText`'s `SoundEngine.PlaySound(12)` tail — W4-g23
            // centralized it in `ChatMonitor::new_text`; drain the queue
            // here so the cue still fires inside this subscriber (the
            // per-frame drain in `frame()` covers the other callers). The
            // old explicit `play_menu` here played it twice (F18).
            self.chat.drain_new_text_cues(&mut self.audio);
            // `if (SoundEngine.FindActiveSound(SoundID.AchievementComplete)
            // == null) SoundEngine.PlayTrackedSound(...)` (`:731-734`).
            let style = crate::achievements::achievement_complete_style();
            if self.audio.find_active_tracked(&style).is_none() {
                self.audio.play_tracked_global(style);
            }
        }
    }

    /// The edit-to-map-queue hook: the edited tile's 3x3 ring queues for
    /// the map refresh — `WorldGen.TileFrame`'s head queues its tile
    /// (`WorldGen.cs:81334`) and `SquareTileFrame`'s walk (`:80185-80197`)
    /// is the port's `reframe_area` ring. The `Main.mapEnabled` gate rides
    /// (`MapUpdateQueue.cs:24`'s `!Main.mapEnabled` return).
    pub(crate) fn queue_map_ring(&mut self, x: i32, y: i32) {
        if !self.settings.map_enabled {
            return;
        }
        let Some(m) = self.map.as_mut() else {
            return;
        };
        for dx in -1..=1 {
            for dy in -1..=1 {
                self.map_queue.add_tile(m, x + dx, y + dy);
            }
        }
    }

    /// The single-tile map enqueue — `MapUpdateQueue.Add(x, y)` at
    /// `MessageBuffer.cs:1153`'s head of the net-`5` tile-change arm (BEFORE
    /// the KillTile/PlaceTile dispatch). The `Main.dedServ` gate
    /// (`MapUpdateQueue.cs:23/43`) is structural: a dedicated server has no
    /// map — the port's listen-server host DOES keep one (`netMode == 2` but
    /// not `dedServ`), so its arm queues too; the
    /// `generatingWorld`/`!mapEnabled` gates ride the callers as elsewhere.
    pub(crate) fn queue_map_tile(&mut self, x: i32, y: i32) {
        if !self.settings.map_enabled {
            return;
        }
        let Some(m) = self.map.as_mut() else {
            return;
        };
        self.map_queue.add_tile(m, x, y);
    }

    /// `MapUpdateQueue.Add(Rectangle)` behind the map-enabled gate — the
    /// `NetMessage.cs:2456` tail of `DecompressTileBlock` (the net-`10`
    /// section snapshot queues its whole rect).
    pub(crate) fn queue_map_area(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if !self.settings.map_enabled {
            return;
        }
        let Some(m) = self.map.as_mut() else {
            return;
        };
        self.map_queue.add_area(m, x, y, w, h);
    }

    /// `WorldGen.RangeFrame`'s map half — the net-`20` tail
    /// (`MessageBuffer.cs:1438`, `WorldGen.cs:81909-81922`): the (vanilla-inverted)
    /// area add plus the border-gated per-tile walk (`WorldGen.cs:82839-82843`).
    pub(crate) fn queue_map_range_frame(
        &mut self,
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
    ) {
        if !self.settings.map_enabled {
            return;
        }
        let Some(m) = self.map.as_mut() else {
            return;
        };
        self.map_queue.add_range_frame(m, start_x, start_y, end_x, end_y);
    }

    pub(crate) fn update_editing(&mut self, dt: f32, screen: Vec2) {
        world_sim::editing::update_editing(self, dt, screen);
    }

    /// The per-frame advance of the pointer clock and the state-change lockout:
    /// `UserInterface.Update`'s countdown, decremented *before* it is read
    /// (`UserInterface.cs:203-204`). `Main.UpdateUIStates`
    /// (`Main.cs:17039`/`:17487-17492`) calls `MenuUI.Update` on **every**
    /// frame, which is why the 200 ms post-`SetState` disable always expires:
    /// gating this on the live side being closed would latch it forever and
    /// silence every button of whichever front screen was open.
    ///
    /// Split out of `frame()` so the front-screen regime (`Main.menuMode ==
    /// 888`) is reachable from a headless test; `dt` is the same frame step
    /// `frame()` uses, pinned to 1/60 under `TR_SHOT`.
    pub(crate) fn tick_pointer_clock(&mut self, dt: f32) {
        self.pointer_ms = self.anim_time as f64 * 1000.0;
        self.pointer.tick(f64::from(dt) * 1000.0);
    }

    /// `Main.CanPauseGame` (`Main.cs:17590-17605`) — the in-game pause gate's
    /// condition. The C# wraps the body in `if (netMode == 0)`; a Host/Client
    /// returns false here (the world keeps updating).
    ///
    /// - unconditional arms: the in-game options window (`ingameOptionsWindow`)
    ///   and the `InGameUI` overlay states — the achievements menu ports to
    ///   [`App::achievements_open`] (the controls-rebind half of the C#'s
    ///   `CurrentState == ManageControlsMenu` has no port UI — deviation). The
    ///   bestiary overlay is an `InGameUI` state but **not** one of the two
    ///   named ones — it never pauses unconditionally (the review-pass
    ///   correction; see the code comment);
    /// - the `autoPause` arm adds `playerInventory` ([`App::inventory_open`]),
    ///   the open-sign latch (`LocalPlayer.sign >= 0` -> `Player::sign`), and
    ///   the other visible `InGameUI` states (`InGameUI.IsVisible`): the
    ///   achievements + bestiary overlays, the emote wheel
    ///   (`emotes.menu_open`, `UIEmotesMenu` via `OpenUIState`), the debug
    ///   commands/loadouts lists (`debug_commands_open`/`debug_loadouts_open`,
    ///   `ToolkitDebugCommands.cs:45/887`) and the virtual-keyboard editors
    ///   (`chest_editing`/`sign_editing`).
    ///
    /// Nothing here draws or rolls RNG: the pause removes phases, adds none.
    pub(crate) fn can_pause_game(&self) -> bool {
        // `Main.cs:17593` — the whole body is inside `if (netMode == 0)`;
        // a Host/Client never returns true (its world keeps updating).
        if !matches!(self.net, NetRole::Off) {
            return false;
        }
        // `flag |= ingameOptionsWindow | (InGameUI.IsVisible && (…ManageControlsMenu || …AchievementsMenu))`
        // (`Main.cs:17596`). The bestiary is an `InGameUI` state too
        // (`IngameFancyUI.OpenUIState(Main.BestiaryUI)` →
        // `Main.InGameUI.SetState`, `Main.cs:42459`/`IngameFancyUI.cs:78`), but
        // its `CurrentState` is neither of the two named ones — it is caught
        // only by the autoPause arm's bare `InGameUI.IsVisible` below, so the
        // bestiary open never pauses by itself.
        let mut flag = self.ingame_options.open || self.achievements_open;
        // `if (autoPause) flag |= playerInventory | (LocalPlayer.sign >= 0) | InGameUI.IsVisible`
        // (`Main.cs:17597-17601`) — the bare `InGameUI.IsVisible` half is the
        // achievements + bestiary overlays; the inventory rides its own arm.
        if self.settings.auto_pause {
            // `Main.cs:17597-17601`: `playerInventory | (LocalPlayer.sign >= 0)
            // | InGameUI.IsVisible`. The chest-rename and sign editors are
            // `Main.InGameUI` states (`IngameFancyUI.cs:137/148` sets
            // `UIVirtualKeyboard`), so `IsVisible` is true and the world
            // pauses; the port's editors are the keyboard front tails. The
            // emote wheel and the debug command/loadout lists ride
            // `IngameFancyUI.OpenUIState` (`Main.cs:43537`,
            // `ToolkitDebugCommands.cs:45/887`) -> `InGameUI.SetState` ->
            // `IsVisible = _currentState != null` (`UserInterface.cs:306`)
            // (A09-0065). `LocalPlayer.sign >= 0` is the live open-sign latch
            // (`player.sign`), not only the keyboard editor (A09-0066).
            flag |= self.inventory_open
                || self.achievements_open
                || self.bestiary_open
                || self.emotes.menu_open
                || self.debug_commands_open
                || self.debug_loadouts_open
                || self.chest_editing()
                || self.sign_editing()
                || self.player.as_ref().is_some_and(|p| p.sign >= 0);
        }
        flag
    }

    /// `Main.ShouldUpdateEntities` (`Main.cs:17717-17726`): the world-preparation
    /// half of the `DoUpdateInWorld` gate (`Main.cs:17278`; the stepper half is
    /// Phase 2). The port installs worlds synchronously at frame boundaries —
    /// [`App::new`], [`App::swap_world`] and `client_install_world` swap the
    /// world in whole — so `_worldPreparationState == Ready` and
    /// `!WorldGen.generatingWorld` hold on every frame the world branch runs
    /// (the C#'s async load states are not ported). The named seam keeps the
    /// `Main.cs:17278` call site 1:1 and gives Phase 2 its gate.
    pub(crate) fn should_update_entities(&self) -> bool {
        true
    }

    /// `Main.DoUpdate_WhilePaused` (`Main.cs:17607-17687`) — what keeps living
    /// while the in-game gate holds. The C# body, arm by arm, and where each
    /// lives in the port:
    ///
    /// - `WorldGen.generatingWorld` early return (`:17609-17612`): the port has
    ///   no generating state (sync loads, see [`App::should_update_entities`]).
    /// - the `controlInv`/`controlCreativeMenu` edge latches → `ToggleInv`/
    ///   `ToggleCreativeMenu` (`:17613-17641`): the port's toggle fires on the
    ///   key event itself (`loop.rs::world_key`, the `cInv`/Escape route) and
    ///   nothing gates it on the pause — the C# UX (items movable while the
    ///   world is frozen) is already the port's. No creative menu exists
    ///   (deviation).
    /// - `playerInventory` → `RefreshInfoAccs`/`DoScrollingInInventory`/
    ///   `dropItemCheck` (`:17643-17648`): no info-accessory pass (deviation);
    ///   the wheel scroll routes through the pointer machine's wheel event
    ///   (S1-H-4, event-driven); `dropItemCheck` runs with a freshly computed
    ///   edge ([`Self::over_ui_hud_slot`]) because the players phase's latch
    ///   is step-gated on paused frames. This block precedes `ChestChangeEvents`
    ///   exactly like the C# (`:17643-17648` before `:17685`). The sign arm
    ///   is the remaining deviation (below).
    /// - `head/body/legs` from `GetEffectiveArmor` (`:17649-17666`): draw-driven
    ///   here — `Player::update_frames`/`render_key` recompute the display rows
    ///   from the equip slots at draw time.
    /// - `editSign`/`editChest` arms (`:17667-17681`): the port has no sign
    ///   editor and the chest-rename editor is a keyboard session (event
    ///   path) — no per-frame clear to port (deviation).
    /// - `Player.tileTargetX/Y` + `LookForTileInteractions`/`ChestChangeEvents`/
    ///   `UpdateNearbyCraftingTiles` (`:17682-17686`): all run here on every
    ///   paused frame — the raw cursor cell `(mouse + screenPosition)/16f`
    ///   (stored in `edit_target`), `editing::look_for_tile_interactions`,
    ///   then `ChestChangeEvents` (a13-mod-05-1: its chest open/close edge
    ///   fires the glow clear + big-mimic check); the crafting adjacency runs
    ///   at draw time via the HUD's `craft::scan_adjacent` (live).
    pub(crate) fn do_update_while_paused(&mut self) {
        // `:17643-17648`: `playerInventory` → `RefreshInfoAccs`/
        // `DoScrollingInInventory`/`dropItemCheck`, BEFORE `ChestChangeEvents`
        // (`:17685`, below). The players phase's edge latch (frame/world.rs) is
        // step-gated while paused, so recompute the same
        // `mouseRightRelease && !mouseInterface` edge here and refresh the
        // latch, else a right-click over the live world could never throw the
        // cursor stack while a paused inventory is open.
        if self.inventory_open {
            let right_click_drop =
                self.place_down && !self.place_prev_down && !self.over_ui_hud_slot();
            self.place_prev_down = self.place_down;
            #[cfg(test)]
            order_witness::push("drop_item_check");
            crate::world_sim::items::drop_item_check(self, right_click_drop);
        }
        // `:17682-17684`: `Player.tileTargetX/Y = (int)(((float)mouseX +
        // screenPosition.X) / 16f)` (the raw cursor cell, no clamp/repoint),
        // then `LookForTileInteractions()` — the same tile-hover pass
        // `update_editing` runs (shared `editing::look_for_tile_interactions`),
        // BEFORE `ChestChangeEvents` (`:17685`).
        let (sw, sh) = self.screen_size();
        let world_pos = self.mouse_world(Vec2::new(sw, sh));
        let (tx, ty) = ((world_pos.x / 16.0) as i32, (world_pos.y / 16.0) as i32);
        self.edit_target = Some((tx, ty));
        crate::world_sim::editing::look_for_tile_interactions(self, tx, ty);
        // `:17685`: `ChestChangeEvents()` — edge-detected on
        // `player.chest`/`lastChest`, so a paused open/close still fires the
        // glow-clear and the big-mimic summon check.
        #[cfg(test)]
        order_witness::push("chest_change_events");
        crate::chest::chest_change_events(self);
    }

    /// `player.mouseInterface`'s stand-in (`Player.cs:5142`, `:5147`): the
    /// cursor-stack drop gate reads `!mouseInterface`, and the port's
    /// per-frame claim is [`Self::mouse_interface_now`] — the whole inventory
    /// grid rect (`Main.cs:42104-42107`), hotbar, coin/ammo rows, shop grid,
    /// housing strip (`:43148-43155`), equip columns/tabs, bestiary/emote
    /// buttons (`:43526-43528`, `:43581-43583`), Sort/QuickStack buttons,
    /// crafting/chest panels and Journey chrome. Shared by the unpaused
    /// `players_phase` latch (`frame/world.rs`) and [`Self::do_update_while_paused`]
    /// (`Main.cs:17643`).
    pub(crate) fn over_ui_hud_slot(&self) -> bool {
        // A08-0024 — the wiring radial's petal hover (`WiresUI.cs:499-502`) is
        // now part of the shared set (`mouse_interface_now`'s head); the OR
        // stays as the direct radial gate.
        self.mouse_interface_now() || self.wires_radial.hovering
    }

    /// The "the world is live now" state that both world-install paths end on:
    /// the front end closes and the legacy menu hands its settings hint back.
    /// `Main.LoadWorld` and the net install both leave `Main.gameMenu` false
    /// (`client_install_world`'s tail is the twin) — exactly one of `front`/`menu`
    /// is ever live (`Review Focus 1`), and in-game neither is.
    pub(crate) fn enter_loaded_world(&mut self) {
        // A08-0254 / `Main.cs:49719-49722` with `IO/WorldFile.cs:2038`: loading
        // a NoTraps world sets `Main.noTrapsWorld`, so the menu draw latches
        // `boulderLogo` (Logo5/Logo6) for the session.
        if self.world.seeds.contains(tr_core::seeds::SeedFlags::NO_TRAPS) {
            crate::menu::set_boulder_logo(true);
        }
        // W4-f39: `WorldFile.LoadWorld`'s season checks (`IO/WorldFile.cs:655-656`
        // — `Main.checkXMas()` then `Main.checkHalloween()` at the load head)
        // followed by `WorldLoaded` (`WorldGen.cs:3260-3261`, `:6869`): the
        // C# head call reads the PREVIOUS world's force statics, `clearWorld`
        // zeroes them (`WorldGen.cs:6924-6927`), `LoadWorldFlags` reads the
        // saved `forceXMasForToday`/`forceHalloweenForToday` (`:2360-2361`)
        // and `forceHalloweenForever`/`forceXMasForever` (`:2490-2491`), and
        // `Player.Hooks.EnterWorld` (called from `Player.Spawn`,
        // `Player.cs:38048`) then re-runs `Main.checkHalloween`/`Main.checkXMas`
        // (`OnWorldLoad`, registered `WorldGen.cs:3260-3261`). The live values
        // at world entry are therefore the date OR THIS world's force flags
        // (c2266/c2267/c2268: the previous world's statics are overwritten by
        // that `WorldLoaded` pair before the world is live, so one derive with
        // the loaded world's flags matches C# end state both on a fresh
        // process and on an in-process `swap_world`).
        let (month, day) = tr_core::season::now_month_day();
        let force_xmas_forever = self
            .world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::ENDLESS_CHRISTMAS);
        let force_halloween_forever = self
            .world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN);
        self.world.xmas = tr_core::season::check_xmas(
            month,
            day,
            self.world.force_xmas_for_today,
            force_xmas_forever,
        );
        self.world.halloween = tr_core::season::check_halloween(
            month,
            day,
            self.world.force_halloween_for_today,
            force_halloween_forever,
        );
        // The `Item.NewItem` spawn funnel mirrors the three season statics
        // (`Item.cs:41860-41906`) from the live world (`Main.halloween` /
        // `Main.xMas` / `Main.tenthAnniversaryWorld`).
        crate::world_sim::items::install_season_flags(&self.world);
        // variants_87 — `ItemVariants`' conditions are live reads of the world
        // flags (`ItemVariants.cs:112-117`); the registry's variant table is
        // keyed by this flag set, so the loaded world re-installs it here. This
        // is the one tail both install paths pass through: the `Main.LoadWorld`
        // route (`main.rs`) and the net client's `client_install_world`.
        crate::registry::install_variant_flags(crate::variants::SeedFlags::from_world(&self.world));
        if self.menu.is_some() {
            self.close_menu();
        }
        self.front = None;
        self.front_backup = None;
        self.front_hint = None;
        self.front_hover_hit = None;
        self.world_seed_copied = None;
        // Port invariant (c1474): a world never enters paused. 1.4.6.2 has no
        // `gamePaused = false` in `WorldFile.LoadWorld`; the reset mirrors the
        // first in-world frame's `gamePaused = false` (`Main.cs:17476`, and
        // `UpdateMenu`'s `:20136`) so the fresh/installed App matches it.
        // (`GameUpdateCount` resets through `ResetGameCounter`,
        // `Main.cs:6725-6728` — the fresh [`App::new`] both install paths
        // build.)
        self.game_paused = false;
        // c2286 — `Player.Spawn(SpawningIntoWorld)`'s `StartPlayTimer`
        // (`Player.cs:38039-38046`): the play-time clock starts on entering
        // the world, not in `App::new` (boot/menu or the `swap_world`
        // rebuild). `frame.rs` mirrors `UpdatePlayTimer` per
        // `FocusHelper.AllowCountingPlayerTime` (focused, not in the menu).
        if self.player.is_some() && self.play_time_started.is_none() {
            self.play_time_started = Some(std::time::Instant::now());
        }
        // W4-g66 gap-fill — the session character's appearance lands on the
        // live player (`Main.ActivePlayerFileData.Player`'s colours; the
        // wings-33/38 dust arms read them).
        self.apply_session_appearance();
        // a04-s112-1 — `Main.expertMode` (`Main.cs:2700`) is a live world
        // getter; the session player's buff flag mirrors it so every
        // `player.buffs.expert_mode` arm (the aiStyle-55 spore steering, the
        // Creeper lunge) sees Expert/Master on entry. The per-tick refresh in
        // `world_sim::player::update_player` keeps it live across the Journey
        // difficulty slider.
        let expert_on_entry = self.expert_mode();
        let master_on_entry = self.master_mode();
        if let Some(p) = self.player.as_mut() {
            p.buffs.expert_mode = expert_on_entry;
            // `Main.masterMode` mirror on entry too: `on_player_entered_world`
            // runs below BEFORE the first `update_player`, so the DYE_HARD
            // sweep would otherwise see a stale `false` for dye slot 9.
            p.buffs.master_mode = master_on_entry;
        }
        // `Player.Spawn` (`Player.cs:37569`): `Main.instantBGTransitionCounter
        // = 10` on world entry (the C# also rescans the waterfalls with
        // `instant: true`, `Main.cs:63543-63545`; the port's rescan reads the same
        // counter in `world_sim/liquids.rs:76`). The static ctor default 2
        // (`Main.cs:66738`, `App::new`) is only the pre-entry value (L1-8).
        self.bg_instant = 10;
        // A09-0245 / `Player.Spawn` (`Player.cs:37909-37924`, the
        // `whoAmI == Main.myPlayer` block): `Main.cameraX = 0f; cameraY = 0f;
        // if (mapTime < 5) mapTime = 5; ... maxQ = true;` — the same trio the
        // teleport fade runs (`main_dust.rs` `raise_map_time(5)`/`arm_max_q()`).
        // `mapTime` gates the legacy lighting -> map export
        // (`LegacyLighting.cs:349`), `maxQ` snaps gfxQuality on the next
        // active second, and the camera zero drops any draw-time camera added
        // by `DoDraw_UpdateCameraPosition`.
        self.camera_state.camera_x = 0.0;
        self.camera_state.camera_y = 0.0;
        if let Some(m) = self.map.as_mut() {
            m.raise_map_time(5);
        }
        self.gfx_quality.arm_max_q();
        // L1-9: `Main.tileFrame`/`tileFrameCounter` are PROCESS state — the
        // C# zeroes them once in `Initialize_AlmostEverything` (`Main.cs:
        // 8679-8680` inside `:8673-8681`, called from `:6782` / `:54029`),
        // never in `LoadWorld` or `clearWorld`. The animator therefore
        // survives a world load (and is carried across `swap_world`'s
        // rebuild); there is no per-load reset.
        // W4-g34 union (research/197 §2.5/§3): the cage tables are PROCESS
        // state — NO world-entry reset. The `:8673-8681` zero loop above
        // covers `tileFrame`/`tileFrameCounter` ONLY; the cage arrays are
        // allocated zeroed once in the STATIC ctor `static Main()`
        // (`Main.cs:66502`, `:66901-66972`) and never re-zeroed per world.
        // The old `cage_anim.reset()` here mis-cited that allocation as
        // `Initialize_TileAndNPCData` — dropped (f14/g33 lifetime).
        // `Main.mapDelay = 2` (`WorldGen.cs:6947`, the world-load reset):
        // the legacy engine owns its counter in the port (S1-E-19 wave B,
        // `LegacyLighting.cs:345-348`); the Color path's export cadence
        // (`WorldMap::update`) gates on the map's own copy
        // (`LightingEngine.cs:82-89`, W4-e18 final sweep).
        if let Some(engine) = self.legacy_light.as_mut() {
            engine.reset_map_delay();
        }
        // `WorldGen.clearWorld`'s `Wiring.ClearAll()` (`WorldGen.cs:6959`,
        // the `WorldFile.cs:1977`/`:3455` load sites): the mech queue and the
        // pump queues empty on every world load — no armed timer or device
        // cooldown crosses worlds (W4-f11 lifecycle census, fold-133).
        self.wiring.clear_all();
        // Mirror `Main.netMode` into `Wiring` for its client gates and the
        // `SetCurrentUser` tick reset (`Wiring.cs:77-88`, `:159`).
        let wiring_net_mode = crate::bug_net::app_net_mode(self) as i32;
        self.wiring.set_net_mode(wiring_net_mode);
        // `LoadWeightedPressurePlates` (`WorldFile.cs:3435-3445`): `Reset()`
        // clears the dictionary, adds every saved point (`:3443`) and arms
        // `NeedsFirstUpdate = true` (`:3438`). The load half filled
        // `World.pressure_plates` (`apply_loaded`); seed the wiring's live
        // pressed set from it so `plate_is_pressed` sees the loaded points
        // and the first wake-up pokes and clears them (c3214/c29826).
        self.wiring.load_pressure_plates(&self.world);
        // `PressurePlateHelper.Reset()` (`PressurePlateHelper.cs:33-40`) also
        // zeroes `PlayerLastPosition`, so the first `UpdatePlayerPosition`
        // after load compares against (0, 0) — the port's previous-position
        // store is `Player.prev_x/prev_y` (`world_sim/player.rs:4699`)
        // (c29824).
        if let Some(p) = self.player.as_mut() {
            p.prev_x = 0.0;
            p.prev_y = 0.0;
        }
        // F5-R — the forced research-achievement recount is the
        // `crate::research::check_research_achievement` call below (the ONE
        // implementation + App.last_research_version latch). The duplicate
        // `AchievementsManager::check_research` call was removed.
        // W4-c36 — `AchievementsHelper.Initialize` (`AchievementsHelper.cs:
        // 89-92`) arms `OnPlayerEnteredWorld` on `Player.Hooks.OnEnterWorld`;
        // the port's world-entry tail is this fn (every install route calls
        // it). The sweep (`:94-198`) feeds the pickup rows and completes the
        // stat/equip flags off the loaded character.
        crate::app::achievement_hooks::on_player_entered_world(self);
        // c4373 — `DontStarveSeed.Initialize` subscribes
        // `Player.Hooks.OnEnterWorld` (`DontStarveSeed.cs:63-66`), fired by
        // `Hooks.EnterWorld(whoAmI)` at the `SpawningIntoWorld` tail
        // (`Player.cs:38048`): `UpdateStarvingState(withEmote: false)`
        // (`DontStarveSeed.cs:68-71`) grants Well Fed 332 silently before the
        // first tick. The hook is unconditional (only the 28800 row needs
        // remix + dontStarve); `timers_ticked = false` = literal `buffTime > 0`.
        if let Some(p) = self.player.as_mut() {
            let dont_starve = self
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::DONT_STARVE);
            let remix = self.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
            let mut emote_sink = crate::buff_effects_frame::FrameEffects::default();
            crate::buff_effects_frame::update_starving_state(
                &mut p.buffs,
                &mut emote_sink,
                dont_starve,
                remix,
                false,
                false,
            );
        }
        // `NPC.SetWorldSpecificMonstersByWorldID` (`WorldFile.cs:771`, the
        // world-load tail): the cavern roster rolls from the world id. The
        // net client's install runs the same tail (`WorldFile.LoadWorld`'s
        // `Netplay.Connection.State != 10` arm skips it there, but the
        // client's `136` join push overwrites the grid verbatim right
        // after — the roll is harmless and keeps SP/host 1:1).
        self.world.set_world_specific_monsters();
        // `SalamanderShellyDadUICollectionInfoProvider` reads the C# static
        // `NPC.cavernMonsterType` live; mirror the world grid onto the bestiary
        // tracker so every tracker-only unlock caller sees this world's grid.
        self.bestiary.cavern_monster_type = self.world.cavern_monster_type;
        if let Some(m) = self.map.as_mut() {
            m.reset_map_delay();
        }
        // W4-f30 — `Player.Hooks.EnterWorld`'s forced research check
        // (`Player.cs:321` → `AchievementsHelper.CheckResearchAchievement(
        // forced: true)`): the world-entry re-count fires 45 (TRASH_COMPACTOR)
        // if half the researchable catalogue is already complete. The tracker
        // loads empty until the Journey sacrifice UI lands (M6-SAVE's world
        // section), so this is inert in play but the call site is wired.
        let (fired, version) =
            crate::research::check_research_achievement(&self.research, self.last_research_version, true);
        self.last_research_version = version;
        if fired {
            let _ = self.notify_progression_net(45);
        }
        // W4-f40 DOC-SWEEP: the lantern world-load clear (`WorldGen.cs:6996`
        // `LanternNight.WorldClear()` + the `SkyManager.Reset` family) lives
        // at the clear-then-restore sites — `swap_world` (ahead of the
        // `App::new` restore) and `client_install_world` (ahead of the tile
        // install) — NOT here: this tail runs AFTER the restore, and a
        // clear here would clobber a loaded lantern night (the C#
        // `clearWorld` precedes `SetOngoingToTemps`, `WorldFile.cs:1977`
        // vs `:173-176`).
    }

    /// `WorldGen.Hooks.OnWorldLoad`'s state writes (`Main.cs:6763-6771`,
    /// `:6890`) for the one world-install route that mutates the live `App`
    /// in place instead of rebuilding through `App::new`: the net client's
    /// `client_install_world`. The boot (`App::new` + `enter_loaded_world`)
    /// and `swap_world` (fresh `App::new` + carried-stream ambience re-arm)
    /// routes already paid these, so this tail is not part of
    /// [`Self::enter_loaded_world`] — running it there would double the
    /// ambience constructor's single global `Next(600, 7200)` draw.
    pub(crate) fn on_world_load_hooks(&mut self) {
        // `Main.cs:6765` — `AmbienceServer = new AmbienceServer()`: the ctor
        // pays `ResetSpawnTime()`'s `Main.rand.Next(600, 7200)`
        // (`AmbienceServer.cs:57-59`, `:131-138`, halved on the
        // tenth-anniversary world) on the live global stream; the
        // `AmbientSky` singleton's frame counter survives (A09-0067).
        let tenth = self
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let old = std::mem::replace(&mut self.ambience, crate::ambience::Ambience::new());
        self.ambience = old.rearmed_at_world_load(self.rngs.global(), tenth);
        // `Main.cs:6766` — `LocalGolfState = new GolfState()`.
        self.golf_state = tr_core::golf_state::GolfState::new();
        // `Main.cs:6767-6770` — `if (!dedServ) Lighting.Clear()`: the active
        // light map, the legacy engine and the per-frame `AddLight` pair
        // (`world_sim/camera.rs`'s `:64269` shape).
        self.light.clear();
        if let Some(engine) = self.legacy_light.as_mut() {
            engine.clear();
        }
        self.entity_lights.clear();
        // `Main.cs:6725-6728`, `:6890` — `ResetGameCounter`:
        // `_gameUpdateCount = 65536u`.
        self.game_update_count = 65536;
    }

    pub(crate) fn is_client(&self) -> bool {
        matches!(self.net, NetRole::Client(_))
    }

    /// `Main.DrawPVPIcons`'s state block (`Main.cs:42654-42676`): the two gates
    /// (`ShouldPVPDraw` = `netMode == 1`, `ShouldTeamSelectDraw`), the local
    /// player's `hostile`/`team` and `Main.teamCooldown`.
    ///
    /// `Main.netMode` is the port's [`App::is_client`]; the port has no
    /// dedicated process, so `NetRole::Host` IS Host & Play, which in the C#
    /// runs the game as a client of its `TerrariaServer.exe` (`netMode == 1`,
    /// `Netplay.StartTcpClient`) — A09-0068. `teamBasedSpawnsSeed`
    /// (`Main.cs:351`) is the `MicroSeedFlags::TEAM_BASED_SPAWNS` micro seed
    /// (`WorldGen.cs:546-549` → `Main.teamBasedSpawnsSeed`): `ShouldTeamSelectDraw`
    /// (`Main.cs:3123-3133`) is `true` in a client or when the seed is enabled.
    pub(crate) fn pvp_icon_state(&self) -> crate::ui::chrome::PvpIconState {
        // `Main.cs:3121` `ShouldPVPDraw => netMode == 1`. `TR_PVP=1` opens
        // the vanilla netsplit gates for screenshots (see
        // [`crate::env::pvp_icons`]); the game rule stays `Main.netMode == 1`.
        // A09-0068: Host & Play (listen-host) draws and clicks the icons too.
        let pvp_draw = self.is_client()
            || matches!(self.net, NetRole::Host(_))
            || self.pvp_icons_forced;
        let (hostile, team) = self
            .player
            .as_ref()
            .map(|p| (p.hostile, p.team))
            .unwrap_or((false, 0));
        // `Main.cs:43118`/`:43144`/`:43791`: while the housing page is up the
        // NPC-heads column pushes the PVP/team icons off-screen (`num3 <=
        // -144`) and every other page draw clears the flag. Computed live from
        // the same housing layout the interface draw uses, so the icon pass sees
        // the current column count (a13-mod-05-4).
        let hide = if self.equip_page == 1 {
            let (sw, sh) = self.hud_screen_size();
            let base_y = ui::inventory::equip_page_base_y(
                sh,
                self.main_m_h(),
                ui::inventory::ExtraAccessoryShow::of(self.player.as_ref()),
            );
            let cells = ui::housing::layout(
                &ui::housing::heads_for(&self.npcs),
                [sw, sh],
                base_y,
                // `ui::inventory::INVENTORY_SCALE` (private): 0.85.
                0.85,
            );
            ui::housing::hide_pvp_icons(&cells, sw)
        } else {
            false
        };
        crate::ui::chrome::PvpIconState {
            pvp_draw,
            // `Main.cs:3123-3133`: `ShouldTeamSelectDraw` — always inside the
            // PVP gate, else `teamBasedSpawnsSeed` (`WorldGen.cs:546-549`).
            team_select_draw: pvp_draw
                || self
                    .world
                    .micro_seeds
                    .contains(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS),
            hide,
            hostile,
            team,
            team_cooldown: self.team_cooldown,
        }
    }

    /// Item physics and pickup on a fixed 60 Hz step (`Item.Update`).
    pub(crate) fn update_items(&mut self, dt: f32) {
        world_sim::items::update_items(self, dt);
    }

    /// Fixed 60 Hz projectile stepping. Damage lands through `Npc::hurt`, so the
    /// hit cooldown and knockback are shared with melee.
    pub(crate) fn update_projectiles(&mut self, dt: f32) {
        world_sim::projectiles::update_projectiles(self, dt);
    }

    /// `Main.ActivePlayerFileData.Player.difficulty`'s port stand-in
    /// (`UIWorldSelect.cs:179` / `UIWorldCreation.cs:319`): the difficulty of
    /// the card `CharPlay` selected (`SelectPlayer`'s `data.SetAsActive()`,
    /// `Main.cs:68049-68057`), else the just-created session draft, else the
    /// fresh `Player()` default 0 (`Player.cs:1654`). The played card is found
    /// by its parked `.plr` path (`App::play_player`) so the list's re-sort
    /// cannot invalidate an index.
    ///
    /// A09-0010 — once the live body was hydrated from that card's `.plr`
    /// (`loaded_player_path`), the live `Player.difficulty` IS
    /// `ActivePlayerFileData.Player.difficulty` (`SetAsActive` assigns that
    /// Player to `Main.player[Main.myPlayer]`, `PlayerFileData.cs:62-66`); it
    /// survives `LoadWorld`/`swap_world`, where the `players` card list does
    /// not (`App::new` rebuilds it empty).
    pub(crate) fn active_player_difficulty(&self) -> u8 {
        if let Some(path) = self.play_player.as_ref() {
            if self.loaded_player_path.as_ref() == Some(path) {
                if let Some(p) = self.player.as_ref() {
                    return p.difficulty;
                }
            }
            if let Some(p) = self.players.iter().find(|p| p.path.as_ref() == Some(path)) {
                return p.difficulty;
            }
        }
        self.session_draft.as_ref().map_or(0, |d| d.difficulty)
    }

    /// `Main.Difficulty` (`Main.cs:2901-2923`): `GameDifficultyLevel.Classic`
    /// (1.0) by default, the override as-is, Expert 2.0 / Master 3.0 for
    /// GameMode 1/2, plus the For-the-Worthy `getGoodWorld` bump. This is the
    /// same formula `frame/draw.rs`'s defence-counter block builds.
    pub(crate) fn world_difficulty(&self) -> f32 {
        let base = self.game_mode_difficulty_override.unwrap_or(match self.world.game_mode {
            1 => 2.0,
            2 => 3.0,
            _ => 1.0,
        });
        base + if self
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY)
        {
            1.0
        } else {
            0.0
        }
    }

    /// `Main.expertMode` (`Main.cs:2899`): `Main.Difficulty >= Expert`.
    pub(crate) fn expert_mode(&self) -> bool {
        self.world_difficulty() >= 2.0
    }

    /// `Main.masterMode` (`Main.cs:2898`): `Main.Difficulty >= Master`.
    pub(crate) fn master_mode(&self) -> bool {
        self.world_difficulty() >= 3.0
    }

    /// Re-sorts `App.worlds` through the active player's Journey flag — the
    /// first key of `UpdateWorldsList` (`UIWorldSelect.cs:156`,
    /// `CanWorldBeJoinedByActivePlayer` `:177-180`). The lone sort site so the
    /// list hop and the favourite toggle cannot disagree (`enter_front`'s
    /// re-list, `flow.rs`'s `UpdateOrder`).
    pub(crate) fn resort_worlds(&mut self) {
        let active_is_creative = self.active_player_difficulty() == 3;
        ui::world_select::sort_worlds(&mut self.worlds, active_is_creative);
        // `UpdateWorldsList` (`UIWorldSelect.cs:153-166`) builds fresh
        // `UIWorldListItem`s on every reorder: the per-card Zenith glitch
        // walkers and the `UICyclingImage` frame counter restart at 0.
        self.world_icon_state.reset(&self.worlds);
    }

    /// Persist the leaving select screen's `UIScrollbar.ViewPosition`:
    /// `Main._characterSelectMenu`/`_worldSelectMenu` are singletons
    /// (`Main.cs:66793-66794`), so re-entering keeps the last scroll (B3).
    fn save_front_scroll(&mut self) {
        match self.front.as_ref() {
            Some(FrontScreen::CharSelect) => self.char_select_scroll = self.front_scroll,
            Some(FrontScreen::WorldSelect) => self.world_select_scroll = self.front_scroll,
            _ => {}
        }
    }

    /// `Main.AutoHost` (`Main.cs:5429-5435`; `LaunchInitializer.cs:53-56`):
    /// `menuMultiplayer = true; menuServer = true;
    /// ClearPendingPlayerSelectCallbacks(); menuMode = 1;`. The `-host` launch
    /// only sets this hosting intent — the listen server starts later from
    /// `Main.HostAndPlay` (`App::start_hosting`) on the world chosen in the
    /// menu (A09-0012).
    pub(crate) fn apply_auto_host(&mut self) {
        self.menu_server = true; // `menuMultiplayer` + `menuServer`
        self.pending_mp_join = false; // `ClearPendingPlayerSelectCallbacks()`
        self.enter_front(FrontScreen::CharSelect); // `menuMode = 1`
    }

    /// Enters a front screen the way `OpenCharacterSelectUI`/
    /// `OpenWorldSelectUI` do (`Main.cs:52346-52350`, `:52362-52366`): the
    /// singleton state is set and `OnActivate` re-lists (`LoadPlayers`/
    /// `LoadWorlds` + `UpdatePlayersList`/`UpdateWorldsList`,
    /// `UICharacterSelect.cs:135-157` / `UIWorldSelect.cs:137-166`). The menu
    /// side closes with the settings sync first.
    pub(crate) fn enter_front(&mut self, mut front: FrontScreen) {
        // `UIWorldSelect.OnDeactivate` (`UIWorldSelect.cs:148-151`) clears the
        // newly-generated latch when the world select is left (K5-10).
        if !matches!(front, FrontScreen::WorldSelect) {
            self.newly_generated_world = None;
            // A08-0209 — the card's `_buttonLabel` UI.SeedCopied latch lives
            // on the replaced item; leaving the screen drops it.
            self.world_seed_copied = None;
        }
        match front {
            FrontScreen::CharSelect => {
                // `UICharacterSelect.OnActivate` (`UICharacterSelect.cs:135-
                // 139`) does `Main.LoadPlayers()` AND
                // `Main.ActivePlayerFileData = new PlayerFileData()` (the
                // play timer's reset rides `SetAsActive`). Reset the port's
                // active-player stand-ins so a re-entry never keeps the
                // previous card's difficulty (F3).
                self.play_player = None;
                self.session_draft = None;
                self.loaded_player_path = None;
                let fakes = crate::env::fake_count("TR_FAKE_CHARS");
                // The listing root is `Main.PlayerPath` (`Main.cs:67065-67075`)
                // — the port's `Terrustaria/Players` (`save.rs`'s mirror).
                // `Main.LoadPlayers` lists ONLY `*.plr` files (`Main.cs:4001-
                // 4032`): no implicit session card. The old `session_entry`
                // ghost drew a character-less row ("this entry has no save
                // file") on a fresh install and let Create "overwrite" it;
                // `FinishCreatingCharacter` writes a real `.plr`
                // (`PlayerFileData.CreateAndSave`, `PlayerFileData.cs:50-63`),
                // so the reopen's disk scan is the created card.
                let dir = save::default_players_dir();
                // A01-0059: the listing's `LoadPlayer` draws on `Main.rand`
                // (`rngs.global()`), not a deterministic `UnifiedRandom(0)`.
                let players =
                    ui::save_list::list_players_with_rng(dir.as_deref(), None, fakes, self.rngs.global());
                self.players = players;
                ui::char_select::sort_players(&mut self.players);
            }
            FrontScreen::WorldSelect => {
                let fakes = crate::env::fake_count("TR_FAKE_WORLDS");
                // The listing root is the port's `Documents/My Games/
                // Terrustaria/Worlds` (`Main.WorldPath`'s directory,
                // `Main.cs:67065-67075`; `save.rs:20-29`).
                let dir = save::default_world_dir().unwrap_or_default();
                // K5-7: the played flag is per active player (`TryGetMapPath`).
                self.worlds =
                    ui::save_list::list_worlds(&dir, fakes, self.play_player.as_deref());
                // `IsNewlyGenerated` (`UIWorldSelect.cs:168-175`): the card for
                // the world this session just created carries the "new" badge.
                let newly = self.newly_generated_world.clone();
                for w in &mut self.worlds {
                    w.newly_generated = match (&newly, &w.path) {
                        (Some(n), Some(p)) => n == p,
                        _ => false,
                    };
                }
                // `UpdateWorldsList` (`UIWorldSelect.cs:153-166`): the re-list
                // sorts by the active player's Journey flag first (`:177-180`).
                self.resort_worlds();
            }
            // The keyboard re-lists nothing (`UIVirtualKeyboard.OnActivate`'s
            // only setup is the gamepad snap point, `:843-850` — out of scope,
            // §J.3). It enters through `open_keyboard`, which parks the menu
            // side the same way.
            FrontScreen::Keyboard(_) => {}
            // The creation screen re-lists nothing — `NewCharacterClick`
            // (`UICharacterSelect.cs:108-114`) just sets `Main.PendingPlayer`
            // and the state. Entering through `enter_front` (the Back/New
            // hops) keeps the single-mode invariant's write pattern.
            FrontScreen::CharCreation(_) => {}
            // The world creator re-lists nothing either — `NewWorldClick`
            // (`UIWorldSelect.cs:110-116`) sets `Main.newWorldName` and the
            // state; the draft rode in from the table row.
            FrontScreen::WorldCreation(_) => {}
            // `UIWorldLoad.OnActivate` (`UIWorldLoad.cs:37-44`) is the
            // gamepad snap point only (out of scope, §J.3) — no re-list.
            // The generation job is started by `finish_creating_world`
            // before the hop (`WorldGen.CreateNewWorld`, `:6607-6625`).
            FrontScreen::WorldLoad(_) => {}
            // `UIReportsPage.OnInitialize` builds the page (`:43-46`);
            // the scroll's `GoToBottom` is set by the opener
            // (`open_reports`), not here — the Back hop re-enters the
            // parked screen, never the reports page itself.
            FrontScreen::Reports(_) => {}
            // The Advanced tab + seeds list build their pages in the ctor
            // (`UIWorldCreationAdvanced.cs:53-60`,
            // `UIWorldCreationAdvancedSecretSeedsList.cs:41-46`) — the
            // draft rode in from the flow row; no re-list. The Advanced
            // ctor's `ProvideUIElement` closures start their glitch state
            // at 0 (`WorldSeedOption_Everything.cs:76-78`).
            FrontScreen::WorldCreationAdvanced(ref mut draft) => {
                // L2-8 — a fresh ctor starts the glitch at 0, but the
                // secret-seeds Back restores the live instance; only rebuild
                // when this is not that return hop.
                if !std::mem::take(&mut self.world_advanced_keep_glitch) {
                    self.world_advanced_glitch =
                        ui::world_creation_advanced::EverythingGlitch::default();
                    // c23532 — `ClickAdvancedSeedMenu` (`UIWorldCreation.cs:
                    // 509-515`) constructs a new `UIWorldCreationAdvanced` on
                    // every open, so its `_titleText` restarts at
                    // `UI.WorldDescriptionDefault` (`:326`) and the Apply
                    // panel at *0.7 (`UIPanel.cs:20`); the hover latch lives
                    // on the shared draft, so clear it on a fresh open only.
                    draft.advanced_hover = ui::world_creation_advanced::HoverLatch::default();
                }
            }
            FrontScreen::SecretSeedsList(ref mut state) => {
                // `UIWorldCreationAdvancedSecretSeedsList.cs:41-46` builds its
                // rows from `SecretSeedsTracker.SeedsForInterface`, i.e. the
                // settings-persisted `"SecretSeeds"` list after
                // `PrepareInterface` (`SecretSeedsTracker.cs:21-40`). The
                // ctor/`OnActivate` is this hub, so the live tracker snapshot
                // seeds here (a11-seed-01-4).
                state.tracked = self.settings.secret_seeds.clone();
            }
            // `UIResourcePackInfoMenu` has no `OnActivate` override — the
            // ctor's `BuildPage` (`:33-38`) is the whole setup; the pack and
            // the back target rode in from `Click_Info`.
            FrontScreen::ResourcePackInfo(_) => {}
            // `Main.OpenResourcePacksMenu` (`Main.cs:52371-52375`): the ctor
            // takes `AssetInitializer.CreateResourcePackList` — the config's
            // saved entries + the directory discovery (`ResourcePackList.
            // FromJson`) — then `PopulatePackList` (`:57`). The back target
            // rode in from the opener (null for the menu row, the hub for
            // `Click_OpenResourcePacksMenu`).
            FrontScreen::ResourcePackSelection(ref mut state) => {
                // L2-4 — `UIResourcePackSelectionMenu` has NO `OnActivate`
                // override (verified: the class declaration at `:17`), so the
                // `SetState(this._resourceMenu)` from the info screen's Back
                // (`:170-173`) must NOT re-run the ctor's
                // `CreateResourcePackList`/`PopulatePackList`. `restored` is
                // the parked-copy marker: keep the live store (unapplied
                // enable/disable/reorder edits) and both scroll positions.
                if !state.restored {
                    let dir = crate::resource_pack::resource_packs_dir();
                    state.packs = match dir {
                        Some(dir) => crate::resource_pack::ResourcePackList::from_config(
                            &self.settings.resource_packs,
                            &dir,
                        ),
                        None => crate::resource_pack::ResourcePackList::default(),
                    };
                    state.populate();
                    state.available_scroll = 0.0;
                    state.enabled_scroll = 0.0;
                }
            }
            // `UIWorkshopSelectResourcePackToPublish.OnActivate` (`:128-135`)
            // → `PopulateEntries` (`:137-151`): the publishable list (no
            // saved state), Branding-None filter + IsCompressed sort. The
            // back target rode in from the hub's opener.
            FrontScreen::WorkshopPublishPacks(ref mut state) => {
                let dir = crate::resource_pack::resource_packs_dir();
                state.packs = match dir {
                    Some(dir) => crate::resource_pack::ResourcePackList::publishable(&dir),
                    None => crate::resource_pack::ResourcePackList::default(),
                };
                state.populate();
                // K9-6 — a return from the publish-info form restores the same
                // instance, whose `UIScrollbar.ViewPosition` survives
                // `PopulateEntries` (only clamped); a fresh open starts at 0.
                if !std::mem::take(&mut self.publish_list_keep_scroll) {
                    state.scroll = 0.0;
                }
            }
            // `UIWorkshopSelectWorldToPublish.OnActivate` (`:125-132`) →
            // `PopulateEntries` (`:134-149`): `Main.LoadWorlds`, drop
            // `!IsValid`, the favourite/name/file sort — NOT the world
            // select's Journey-first sort. The back target rode in from the
            // hub's opener.
            FrontScreen::WorkshopPublishWorlds(ref mut state) => {
                let fakes = crate::env::fake_count("TR_FAKE_WORLDS");
                let dir = save::default_world_dir().unwrap_or_default();
                let mut worlds = ui::save_list::list_worlds(&dir, fakes, self.play_player.as_deref());
                worlds.retain(|w| w.valid);
                ui::workshop_publish::sort_publish_worlds(&mut worlds);
                state.worlds = worlds;
                // A08-0052 — `PopulateEntries` builds fresh list items
                // (`UIWorkshopSelectWorldToPublish.cs:147`), so each row's
                // `UICyclingImage`/`UpdateGlitchAnimation` restarts at 0.
                state.icon_state.reset(&state.worlds);
                if !std::mem::take(&mut self.publish_list_keep_scroll) {
                    state.scroll = 0.0;
                }
            }
            // `UIWorkshopWorldImport.OnActivate` (`:131-140`):
            // `UpdateWorkshopWorldList` (`:142-153`) returns early without
            // `SocialAPI.Workshop`, so `UpdateWorldsList` (`:155-166`)
            // sorts an empty list — the screen is always empty live. The
            // back target rode in from the hub's opener.
            FrontScreen::WorkshopImportWorlds(ref mut state) => {
                state.worlds.clear();
                ui::workshop_publish::sort_publish_worlds(&mut state.worlds);
                // A08-0052 — `UpdateWorldsList` builds fresh list items
                // (`UIWorkshopWorldImport.cs:164`).
                state.icon_state.reset(&state.worlds);
                state.scroll = 0.0;
            }
            // `UIWorkshopHub` has no `OnActivate` override — `EnterHub`
            // (`:40-43`) fires the empty `OnWorkshopHubMenuOpened` event
            // (`:368-373`); no re-list. The back target rode in from the
            // opener (null from the menu row).
            FrontScreen::WorkshopHub(_) => {}
            // `AWorkshopPublishInfoState` has no `OnActivate` override: the
            // ctor's `OnInitialize` (`:75-99`) builds the whole form and
            // `SetDefaultOptions` (`:101-111`) imports the found-entry state;
            // the data object + back target rode in from the list click. K9-6.
            FrontScreen::WorkshopPublishInfo { .. } => {}
        }
        self.park_menu();
        self.front = Some(front);
        // A fresh `UIState` builds a fresh `UIList`, whose scrollbar starts at
        // `_viewPosition = 0` (`UIScrollbar.cs:17`) — but the char/world select
        // screens are the C# singletons (`Main.cs:66793-66794`), so their
        // `ViewPosition` survives a re-entry (B3).
        self.front_scroll = match self.front.as_ref() {
            Some(FrontScreen::CharSelect) => self.char_select_scroll,
            Some(FrontScreen::WorldSelect) => self.world_select_scroll,
            _ => 0.0,
        };
        self.front_scroll_drag = None;
        self.front_scroll_handle_hover = false;
        // A08-0294 — `SetView` (`UIScrollbar.cs:72-78`) clamps the persistent
        // `_viewPosition` after the re-list above (`UpdatePlayersList`/
        // `UpdateWorldsList`), so a Delete's shrunken list leaves the saved
        // offset clamped instead of resurrecting it when cards are added back.
        self.clamp_front_scroll();
        // a11-cs-02-5: a fresh screen's first input pass may read the restored
        // `ViewPosition` (the singleton retention above) — the snapshot starts
        // at the same offset the first draw will use.
        self.front_scroll_drawn = self.front_scroll;
        // `UserInterface.SetState`'s `ResetState` (`UserInterface.cs:295-299`):
        // a button held across the switch must not read as a fresh press edge
        // on the new screen, and the next press is locked out for 200 ms.
        self.pointer
            .reset_on_state_change([self.front_mouse_down, self.place_down]);
        self.pointer_ms = self.anim_time as f64 * 1000.0;
    }

    /// Opens the virtual keyboard the way `RenameButtonClick` does
    /// (`Main.clrInput()` + `Main.MenuUI.SetState(state)`,
    /// `UICharacterListItem.cs:197-201`): the ctor args become the session's
    /// [`ui::keyboard::Request`], the [`ui::keyboard::KeyboardState`] seeds
    /// from them (`:429-433`), and `back` is the `_cancelAction` target. The
    /// menu side closes with the settings sync first, so exactly one of
    /// `front`/`menu` stays live (Review Focus 1).
    pub(crate) fn open_keyboard(&mut self, request: ui::keyboard::Request, back: FrontScreen) {
        self.open_keyboard_with_tail(request, Some(back), KeyboardTail::Rename);
    }

    /// The [`App::open_keyboard`] twin for the creator's naming flows — the
    /// `tail` selects the submit behaviour (`KeyboardTail`). `back: None`
    /// backs the in-game chest rename (`IngameFancyUI.Close` returns to
    /// gameplay, `:162-188`).
    pub(crate) fn open_keyboard_with_tail(
        &mut self,
        request: ui::keyboard::Request,
        mut back: Option<FrontScreen>,
        tail: KeyboardTail,
    ) {
        let state = ui::keyboard::KeyboardState::new(&request);
        // A08-0409 — `Main.MenuUI.SetState(state)` (`UserInterface.cs:290-299`)
        // runs the hovered element's `MouseOut` before `ResetState` nulls
        // `_lastElementHover`: leaving the live Advanced tab for the seed
        // keyboard executes `ClearOptionDescription`
        // (`UIWorldCreationAdvanced.cs:397-400`), so the ctor default title
        // does not stay stuck when the pointer is still over the seed plate.
        if let Some(FrontScreen::WorldCreationAdvanced(draft)) = back.as_mut() {
            draft.advanced_hover.on_keyboard_state_change();
        }
        // A09-0246 — `UIWorldSelect.OnDeactivate` (`UIWorldSelect.cs:147-151`):
        // the world card's rename opens the keyboard through `SetState`, which
        // deactivates the select screen and clears `NewlyGeneratedWorld`.
        if matches!(self.front, Some(FrontScreen::WorldSelect)) {
            self.newly_generated_world = None;
        }
        self.park_menu();
        // A10-0068 — a front keyboard session supersedes the short-screen
        // inline sign editor: never let `App::sign_editing` see both.
        self.sign_inline = None;
        // The keyboard opens over a select screen for the card renames; the
        // singleton's scrollbar keeps its `ViewPosition` across the hop (B3).
        self.save_front_scroll();
        self.front = Some(FrontScreen::Keyboard(Box::new(KeyboardSession {
            request,
            state,
            back,
            tail,
            rename_index: None,
            text_tint: [1.0; 4],
        })));
        // `Main.MenuUI.SetState(state)` (`UICharacterCreation.cs:1686` and the
        // other openers) runs `ResetState` (`UserInterface.cs:299`), arming
        // the 200 ms state-change click lockout (`:178`) and dropping the old
        // screen's scroll/drag state exactly like `enter_front` does (c2269-
        // c2272): a fresh `UIState` builds a fresh `UIList` whose scrollbar
        // starts at 0 (`UIScrollbar.cs:17`).
        self.front_scroll = 0.0;
        self.front_scroll_drag = None;
        self.front_scroll_handle_hover = false;
        self.front_scroll_drawn = 0.0;
        self.pointer
            .reset_on_state_change([self.front_mouse_down, self.place_down]);
        self.pointer_ms = self.anim_time as f64 * 1000.0;
    }

    /// The unified open-container index (`Player.chest`, `Player.cs:2876`):
    /// -1 closed, -2..-5 the banks (`bank.rs`'s `bank_for_chest`), >= 0 the
    /// `App.world_chests` store index. The -1 answer when no player is live
    /// (the front screens park the world routes).
    pub(crate) fn open_container(&self) -> i32 {
        self.player
            .as_ref()
            .map_or(crate::bank::CHEST_CLOSED, |p| p.chest)
    }

    /// Every active player's open world-chest index (c4652): the port's
    /// occupied-chest set for the C# 255-player loops — the local player's
    /// `open_container()` plus every remote peer's synced `PlayerNet.chest`
    /// (`Chest.IsPlayerInChest` `Chest.cs:267-277`, `UsingChest` `:494-507`,
    /// `GetCurrentlyOpenChests` `:279-290`, `UpdateChestFrames` `:3632-3648`).
    /// The banks (`< 0`) are excluded like the C# `> -1` gate.
    pub(crate) fn open_chest_indices(&self) -> Vec<i32> {
        let mut open: Vec<i32> = Vec::with_capacity(1 + self.remote_players.len());
        let local = self.open_container();
        if local >= 0 {
            open.push(local);
        }
        for (&id, peer) in self.remote_players.iter() {
            if id == self.local_id {
                continue;
            }
            if let Some(idx) = peer.chest {
                let idx = idx as i32;
                if idx >= 0 {
                    open.push(idx);
                }
            }
        }
        open
    }

    /// `Main.editChest` (`Main.cs:1747`) — the port's editor is exactly "the
    /// chest-rename keyboard session is open" (`IngameFancyUI.cs:124` sets
    /// it, the submit/cancel closures clear it).
    pub(crate) fn chest_editing(&self) -> bool {
        matches!(
            self.front.as_ref(),
            Some(FrontScreen::Keyboard(s)) if s.tail == KeyboardTail::ChestRename
        )
    }

    /// `Main.npcChatText`'s editor read (`ChestUI.cs:113`) — the live
    /// keyboard text while the chest editor is open
    /// (`UIVirtualKeyboard.cs:1061-1067`'s sync), "" otherwise.
    pub(crate) fn chest_edit_text(&self) -> &str {
        match self.front.as_ref() {
            Some(FrontScreen::Keyboard(s)) if s.tail == KeyboardTail::ChestRename => {
                s.state.text.as_str()
            }
            _ => "",
        }
    }

    /// `Main.editSign` (`Main.cs:1745`) — true while the ctx-1 sign editor is
    /// live: the `KeyboardTail::SignEdit` keyboard session (`screenHeight >
    /// 700`) OR the short-screen inline `Main.InputTextSign` editor
    /// (`App::sign_inline`, A10-0068). `IngameFancyUI.cs:95` sets it, the
    /// submit/cancel closures clear it. W4-f22.
    pub(crate) fn sign_editing(&self) -> bool {
        self.sign_inline.is_some()
            || matches!(
                self.front.as_ref(),
                Some(FrontScreen::Keyboard(s)) if s.tail == KeyboardTail::SignEdit
            )
    }

    /// `CopyTextToSign` (`UIVirtualKeyboard.cs:1049-1059`) — the live editor
    /// text while the sign editor is open: the inline editor's
    /// `Main.npcChatText` directly (`Main.GetInputText(npcChatText, ...)`,
    /// `Main.cs:20068`), else the keyboard session's text (the per-tick
    /// `Main.npcChatText` sync), "" otherwise.
    pub(crate) fn sign_edit_text(&self) -> &str {
        if self.sign_inline.is_some() {
            return self.npc_chat_text.as_str();
        }
        match self.front.as_ref() {
            Some(FrontScreen::Keyboard(s)) if s.tail == KeyboardTail::SignEdit => {
                s.state.text.as_str()
            }
            _ => "",
        }
    }

    /// The submit tail. The card-rename tails run `OnFinishedSettingName`
    /// (`UICharacterListItem.cs:208-214` / `UIWorldListItem.cs:427-432` —
    /// the `.plr`/world-file read-modify-write, research/19 M1); the
    /// creator's naming tails run
    /// `OnFinishedNaming` (`:1684-1689`: the trimmed name lands in the draft,
    /// `SetState(this)` restores the screen) and `OnFinishedNamingAndCreating`
    /// (`:1696-1702`: the same, then `FinishCreatingCharacter`). The chest
    /// rename tail runs `ChestUI.RenameChestSubmit` + `Close(quiet: true)`
    /// (`IngameFancyUI.cs:148-156`).
    pub(crate) fn keyboard_submit(&mut self) {
        let Some(FrontScreen::Keyboard(session)) = self.front.as_ref() else {
            return;
        };
        let name = session.state.text.trim().to_string();
        // The chest submit reads the live untrimmed text — the C# submit
        // closure ignores its trimmed argument (`UIVirtualKeyboard.cs:363`,
        // `Main.npcChatText`'s sync `:1061-1067`). The sign submit is the
        // same shape (`CopyTextToSign`, `:1049-1059` — `Main.SubmitSignText`
        // reads `Main.npcChatText`, not the closure's `s`).
        let live_text = session.state.text.clone();
        let back = session.back.clone();
        // `RenameButtonClick`'s `this._data` — the card the keyboard belongs
        // to (`UICharacterListItem.cs:196-206`, `UIWorldListItem.cs:415-425`).
        let rename_index = session.rename_index;
        let tail = session.tail;
        // `InternalSubmit`'s cue (`SoundEngine.PlaySound(10)`,
        // `UIVirtualKeyboard.cs:1074-1082`, `:1079`) — the callers'
        // `TextIsValidForSubmit` gates already ran (`:358-365`'s click gate,
        // `keyboard_enter`'s `CanSubmit`). Sound 10 is the single-voice menu
        // pool (`LegacySoundPlayer.cs:750-755`), i.e. `play_menu` (c2273).
        self.audio.play_menu("Menu_Open");
        match session.tail {
            KeyboardTail::Rename => {
                // `UICharacterListItem.OnFinishedSettingName` (`:208-214`):
                // `Main.menuMode = 10` (the saving pass-through), `_data.Rename`
                // (`PlayerFileData.cs:207-214` — the `.plr` read-modify-write),
                // then `OpenCharacterSelectUI`'s re-list.
                self.rename_player_entry(rename_index, &name);
                self.enter_front(back.expect("the rename tail is built with a back screen"));
            }
            KeyboardTail::WorldRename => {
                // `UIWorldListItem.OnFinishedSettingName` (`:427-432`):
                // `Main.menuMode = 10` + `_data.Rename` -> `WorldGen.RenameWorld`
                // (`WorldGen.cs:6667-6699`); the rename callback's `menuMode = 6`
                // (`IO/WorldFileData.cs:448-451`) reopens the world select — the
                // port's world file keeps its stem (the vanilla
                // `GetWorldPathFromName` move is the cloud path's, `:433`), so
                // the re-list re-reads the rewritten header.
                //
                // `RenameWorldCallBack` (`WorldGen.cs:6681-6689`): on
                // `loadFailed` the callback is NOT invoked, so the callback's
                // sound 10 (`GetRenameCallback`, `IO/WorldFileData.cs:473-479`)
                // does not play — only the `InternalSubmit` cue above. The
                // `rename_world_entry` seam signals a failed write by setting
                // `front_hint` and keeps the card's old name; probe that before
                // deciding to play the callback cue (c0215).
                let hint_before = self.front_hint.take();
                self.rename_world_entry(rename_index, &name);
                let failed = self.front_hint.is_some();
                let renamed = !failed
                    && rename_index
                        .is_some_and(|i| self.worlds.get(i).is_some_and(|w| w.name == name));
                if !failed {
                    self.front_hint = hint_before;
                }
                if renamed {
                    // `GetRenameCallback:473` — sound 10 (single-voice menu
                    // pool, `LegacySoundPlayer.cs:750-755` -> `play_menu`; c2273).
                    self.audio.play_menu("Menu_Open");
                }
                self.enter_front(back.expect("the rename tail is built with a back screen"));
            }
            KeyboardTail::Name => {
                let mut back = back.expect("the naming tail is built with a back screen");
                if let FrontScreen::CharCreation(state) = &mut back {
                    state.draft.name = name;
                }
                self.enter_front(back);
            }
            KeyboardTail::NameAndCreate => {
                let mut back = back.expect("the naming tail is built with a back screen");
                if let FrontScreen::CharCreation(state) = &mut back {
                    state.draft.name = name;
                }
                self.enter_front(back);
                self.finish_creating_character();
            }
            // `OnFinishedSettingName` (`UIWorldCreation.cs:726-731`): the
            // trimmed name lands (`UpdateInputFields` -> `SetContents`), the
            // creation screen returns through `GoBackHere` (`:730`).
            KeyboardTail::WorldName => {
                let mut back = back.expect("the world-name tail is built with a back screen");
                if let FrontScreen::WorldCreation(draft) = &mut back {
                    draft.name = name;
                }
                self.enter_front(back);
            }
            // `OnFinishedSettingSeed` (`:817-898`): the trimmed seed lands;
            // a classic option text selects the option (sound 24, `:834`),
            // a micro-seed text joins the entered list and re-enables the
            // parked ones (`:836-842`); the special-seed ring particles are
            // not drawn (W4-d85 deviation), but the unlock burst's `Main.rand`
            // draws are consumed (`prefix::secret_seed_particle_draws`, c2274).
            // The g24 `a9774d2a` cue arms folded onto this body (W4-g24 FINAL
            // over W4-g22's probe).
            KeyboardTail::WorldSeed => {
                let mut back = back.expect("the world-seed tail is built with a back screen");
                let draft = match &mut back {
                    FrontScreen::WorldCreation(draft)
                    | FrontScreen::WorldCreationAdvanced(draft) => Some(draft),
                    _ => None,
                };
                let mut newly_enabled = false;
                if let Some(draft) = draft {
                    // K5-11: the C# state write trims + caps at 40 before any
                    // special-text/micro-seed handling (`:819-828`).
                    let copied = draft.set_seed_text(&name);
                    if copied {
                        // `TryApplyingCopiedSeed` (`WorldFileData.cs:219-274`)
                        // enabled the parsed micro seeds itself; the tail loop
                        // passes `playSound: true` for the FIRST enable and
                        // false after (`:269-273`), so exactly one
                        // `MenuAccept` plays when the list is non-empty, and
                        // the classic `GetOptionFromSeedText`/`CheckInput`
                        // arms are skipped (`UIWorldCreation.cs:820-824`).
                        if !draft.secret_texts.is_empty() {
                            self.audio
                                .play_tracked_global(crate::audio::menu_accept_style());
                        }
                    } else {
                        // `GetOptionFromSeedText` (`:829`) + `SelectOption` for
                        // EVERY non-copied seed text (A10-2) — see
                        // [`NewWorldDraft::resolve_seed_option_from_text`].
                        if draft.resolve_seed_option_from_text() {
                            self.audio.play_single_voice("Chat", -1.0, -1.0); // `SoundEngine.PlaySound(24)` (`:834`) — case-24 single-voice pool (no Stop, no draws)
                        }
                        // `OnFinishedSettingSeed`'s secret arm (`:840-892`):
                        // `CheckInputForSecretSeed` resolves the seed by
                        // NORMALISED id (`TryGet`), and the add + enable run
                        // only while that `SecretSeed` is not enabled
                        // (`!secretSeed.Enabled`, `:842`; `SecretSeed.Enable`
                        // plays the seed's sound only when it newly enables,
                        // `WorldGen.cs:510-525`). `ClearSeedText()` (`:891`,
                        // `:517-522`) runs for EVERY valid secret input: the
                        // box empties and `_isSpecialSeedText = false`.
                        if let Some(secret_id) =
                            tr_core::seeds::check_input_for_secret_seed(&draft.seed)
                        {
                            let already_enabled = draft
                                .secret_texts
                                .iter()
                                .any(|text| {
                                    tr_core::seeds::check_input_for_secret_seed(text)
                                        == Some(secret_id)
                                });
                            if !already_enabled {
                                let text = draft.seed.clone();
                                draft.secret_texts.push(text);
                                draft.enable_secret_seed_options(true);
                                self.audio
                                    .play_tracked_global(crate::audio::menu_accept_style());
                                newly_enabled = true;
                            }
                            draft.seed.clear();
                            draft.is_special_seed_text = false;
                        }
                    }
                    // `SecretSeed.Enable` (`WorldGen.cs:510-525`) →
                    // `SecretSeedsTracker.AddSeedToTrack` + `Main.SaveSettings`
                    // (`:47-55`): every seed this submit enabled joins the
                    // persisted `"SecretSeeds"` list, so the Advanced tab's row
                    // set keeps it after a restart (a11-seed-01-4). The typed
                    // path and the list toggle write the same tracker.
                    let enabled_texts = draft.secret_texts.clone();
                    let mut tracked = false;
                    for text in enabled_texts {
                        // `AddSeedToTrack` stores `seed.TextThatWasUsedToUnlock`
                        // (`SecretSeedsTracker.cs:51`), the regex-sanitized input
                        // `CheckInputForSecretSeed` sets (`WorldGen.cs:505-506`),
                        // not the raw typed text (c0217).
                        let unlock_text = secret_seed_unlock_text(&text);
                        tracked |= self.settings.track_secret_seed(&unlock_text);
                    }
                    if tracked {
                        if let Err(e) = self.settings.save() {
                            log::warn!("secret seed config save failed: {e}");
                        }
                    }
                }
                if newly_enabled {
                    // c2274 — the C# unlock burst's `Main.rand` draws
                    // (`UIWorldCreation.cs:854-889`): the particle visuals are
                    // not rendered (ANALYSIS W4-d85), the shared stream advances.
                    let two_sided = matches!(&back, FrontScreen::WorldCreationAdvanced(_));
                    crate::prefix::secret_seed_particle_draws(self.rngs.global(), two_sided);
                }
                self.enter_front(back);
            }
            // `OnFinishedNamingAndCreating` (`:975-979`): the name lands,
            // then `FinishCreatingWorld` (`:981-1005`).
            KeyboardTail::WorldNameAndCreate => {
                let mut back =
                    back.expect("the world-name-and-create tail is built with a back screen");
                if let FrontScreen::WorldCreation(draft) = &mut back {
                    draft.name = name;
                }
                self.enter_front(back);
                if let Some(FrontScreen::WorldCreation(draft)) = self.front.clone() {
                    self.finish_creating_world(draft);
                }
            }
            // `ChestUI.RenameChestSubmit` + `Close(quiet: true)`
            // (`IngameFancyUI.cs:148-156`) — the name lands, the keyboard
            // closes back into gameplay.
            KeyboardTail::ChestRename => {
                crate::chest::rename_submit(self, &live_text);
            }
            // `Main.SubmitSignText` + `Close(quiet: true)`
            // (`IngameFancyUI.cs:137-140`) — the live text lands on the
            // record, the netMode-1 client sends `47`, the keyboard closes
            // back into gameplay (W4-f22).
            KeyboardTail::SignEdit => {
                crate::signs::submit_sign_text(self, &live_text);
            }
            // `SubmitVirtualText` (`UIWrappedSearchBar.cs:184-188`): the
            // trimmed text lands in the search bar and the list returns
            // (`SetState(this)`); the list rebuilds its rows from the new
            // contents (`searchbar_OnSearchContentsChanged`).
            KeyboardTail::DebugCommandSearch => {
                self.debug_commands_search = name;
                // a13-click-03-3: the C# only re-adds the rows
                // (`searchbar_OnSearchContentsChanged`), so the retained
                // scrollbar view is clamped, not reset (`UIScrollbar.SetView`,
                // `:72-78`; `UIList.Clear`, `UIList.cs:97-101`).
                let rows = crate::ui::debug_commands::visible_commands(&self.debug_commands_search);
                let (sw, sh) = self.hud_screen_size();
                self.debug_commands_scroll = crate::ui::debug_commands::clamp_view(
                    self.debug_commands_scroll,
                    rows.len(),
                    glam::Vec2::new(sw, sh),
                );
                self.front = None;
            }
            // The loadouts twin — `SubmitVirtualText` trims first
            // (`UIWrappedSearchBar.cs:186`), then
            // `searchbar_OnSearchContentsChanged` latches `_lastSearch`
            // (`:94`) with the trimmed contents.
            KeyboardTail::DebugLoadoutSearch => {
                self.set_debug_loadouts_search(name);
                self.front = None;
            }
            // `UIWorldGenDebug`'s search bar: `SubmitVirtualText` trims the
            // text into `searchText` (`UIWrappedSearchBar.cs:185-189`,
            // `UIWorldGenDebug.cs:1037-1040`), then `GoBackFromVirtualKeyboard`
            // restores the parked loading-screen overlay (`SetState(this)`).
            KeyboardTail::WorldGenDebugSearch => {
                self.worldgen_debug_search = name;
                if let Some(back) = back {
                    self.enter_front(back);
                } else {
                    self.front = None;
                }
            }
            // `OnFinishedSettingName` (`UIWorkshopImportWorldListItem.cs:
            // 107-114`): `SocialAPI.Workshop` is null, so the import never
            // runs and no state change happens — the keyboard stays open,
            // exactly like the source. The notice is the port's channel.
            KeyboardTail::WorldImport => {
                self.front_hint = Some(format!(
                    "Importing \"{name}\" is not ported yet (no Steam Workshop)"
                ));
            }
        }
    }

    /// The cancel tail — `_cancelAction` (`UIVirtualKeyboard.cs:86`) is the
    /// card lists' `GoBackHere` (`UICharacterListItem.cs:214-216`,
    /// `UIWorldListItem.cs:428-430`): reopen the screen the keyboard came
    /// from, no rename, no notice. The chest rename tail runs
    /// `ChestUI.RenameChestCancel` + `Close(quiet: true)`
    /// (`IngameFancyUI.cs:152-156`) — back into gameplay, nothing written.
    pub(crate) fn keyboard_cancel(&mut self) {
        let Some(FrontScreen::Keyboard(session)) = self.front.as_ref() else {
            return;
        };
        let is_chest = session.tail == KeyboardTail::ChestRename;
        let is_sign = session.tail == KeyboardTail::SignEdit;
        let live_text = session.state.text.clone();
        let is_debug_search = matches!(
            session.tail,
            KeyboardTail::DebugCommandSearch | KeyboardTail::DebugLoadoutSearch
        );
        let back = session.back.clone();
        // `Cancel`'s cue (`SoundEngine.PlaySound(11)`,
        // `UIVirtualKeyboard.cs:1084-1091`, `:1088`) — the C# cancels play it before the
        // `_cancelAction` (the buttons `:321`/:387, Escape's
        // `TryEscapingMenu` :806-810).
        self.audio.play_menu("Menu_Close");
        if is_chest {
            crate::chest::rename_cancel(self);
            return;
        }
        if is_sign {
            // `Main.InputTextSignCancel` + `Close(quiet: true)`
            // (`IngameFancyUI.cs:141-144`): the cancel cache parks the live
            // text, `npcChatText` re-reads the stored record (W4-f22).
            crate::signs::input_text_sign_cancel(self, &live_text);
            return;
        }
        if is_debug_search {
            // `GoBackFromVirtualKeyboard` (`UIWrappedSearchBar.cs:190-197`):
            // the list returns with its contents unchanged.
            self.front = None;
            return;
        }
        self.enter_front(back.expect("the cancel tail is built with a back screen"));
    }

    /// One printable character from the physical keyboard — `Main.GetInputText`'s
    /// result landing in `this.Text` (`UIVirtualKeyboard.cs:778-788`). That
    /// path never touches `KeyState`, so a seeded Shift stays latched (the
    /// on-screen keys' [`ui::keyboard::type_char`] is the only unlatcher).
    pub(crate) fn keyboard_character(&mut self, c: char) {
        if let Some(FrontScreen::Keyboard(session)) = self.front.as_mut() {
            ui::keyboard::write_str(&mut session.state, &c.to_string());
        }
    }

    /// `_text.MinWidth` for the bestiary search box: `Font.MeasureString(Text)
    /// * 0.8` + 12 px padding per side (`UITextPanel.cs:132-134`);
    /// `UISearchBar.cs:101` compares `_text.GetDimensions().X + (int)_text.MinWidth.Pixels`.
    fn bestiary_search_measure(
        renderer: Option<&SpriteRenderer>,
        lookups: &crate::assets::Lookups,
        text: &str,
    ) -> f32 {
        let w = match renderer {
            Some(r) => crate::ui::text::hud_text_width(r, lookups, text, 0.8),
            None => crate::ui::text::ui_font_width(lookups, text, 0.8)
                .unwrap_or(text.chars().count() as f32 * 8.0 * 0.8),
        };
        w + 24.0
    }

    /// The inner search bar's element rect + text x for the bestiary box
    /// (`UIWrappedSearchBar.AddSearchBar`: the box panel `SetPadding(0)`, the
    /// inner `UISearchBar` fills it and `_text` fills the bar).
    fn bestiary_search_geom(&self) -> ([f32; 4], f32) {
        let (sw, sh) = self.hud_screen_size();
        let bar = crate::ui::bestiary_screen::search_bar_rect(Vec2::new(sw, sh));
        let (_button, box_rect, _cancel) = crate::ui::bestiary_screen::search_pieces(bar);
        (box_rect, box_rect[0])
    }

    /// `UISearchBar.OnActivate` (`UISearchBar.cs:198-201`), reached through
    /// `UserInterface.SetState` → `state.Activate()` (`UserInterface.cs:303`)
    /// on every bestiary open: `SetContents(actualContents, forced: true)`
    /// re-trims the display and fires `OnContentsChanged` →
    /// `UpdateSearchContents` → `OnSearchContentsChanged`
    /// (`UIBestiaryTest.cs:311-315`), rebuilding the working set (A08-0165).
    pub(crate) fn bestiary_search_activate(&mut self) {
        let (elem_rect, text_x) = self.bestiary_search_geom();
        let changed = {
            let renderer = self.renderer.as_ref();
            let lookups = &self.lookups;
            let bar = &mut self.bestiary_ui.search;
            bar.on_activate_trimmed(elem_rect, text_x, 0, |t| {
                Self::bestiary_search_measure(renderer, lookups, t)
            })
        };
        if changed {
            let contents = self.bestiary_ui.search.search_string.clone();
            let (sw, sh) = self.hud_screen_size();
            self.bestiary_ui
                .on_search_changed(&contents, &self.bestiary, Vec2::new(sw, sh));
            self.bestiary_selected = None;
        }
    }

    /// The bestiary search bar's text input (`UISearchBar.DrawSelf:145-167`):
    /// while `IsWritingText`, `Main.GetInputText` edits `actualContents`
    /// every frame and `SetContents` fires `OnSearchContentsChanged` →
    /// `UpdateBestiaryContents`. The port appends the character through the
    /// bar's 50-unit cap and runs the `:83` `TrimDisplayIfOverElementDimensions(0)`
    /// at set time (the search-bar box rect + `_text.MinWidth` measure), then
    /// rebuilds.
    pub(crate) fn bestiary_search_character(&mut self, c: char) {
        let (elem_rect, text_x) = self.bestiary_search_geom();
        let contents = {
            let renderer = self.renderer.as_ref();
            let lookups = &self.lookups;
            let bar = &mut self.bestiary_ui.search;
            if !bar.bar.is_writing_text {
                return;
            }
            let next = format!("{}{}", bar.bar.actual_contents, c);
            // `UISearchBar.SetContents` (`UISearchBar.cs:83`) trims the display
            // to the element width and writes `actualContents = _text.Text`
            // (`:111`) before OnContentsChanged.
            bar.set_contents_trimmed(&next, false, elem_rect, text_x, 0, |t| {
                Self::bestiary_search_measure(renderer, lookups, t)
            });
            bar.search_string.clone()
        };
        let (sw, sh) = self.hud_screen_size();
        self.bestiary_ui
            .on_search_changed(&contents, &self.bestiary, Vec2::new(sw, sh));
        self.bestiary_selected = None;
    }

    /// The physical Backspace while the search bar writes —
    /// `Utils.TrimLastCharacter` through the same contents path
    /// (`UITextBox.Backspace:56-62`, the tail-drop form).
    /// `UISearchBar.SetContents` (`UISearchBar.cs:67-89`) is a no-op on a
    /// same-string write and only fires `OnContentsChanged` inside the `if`
    /// (`:69`, `:84-87`), so Backspace on an empty box neither rebuilds the
    /// contents nor deselects the entry (c0218).
    pub(crate) fn bestiary_search_backspace(&mut self) {
        let (elem_rect, text_x) = self.bestiary_search_geom();
        let changed = {
            let renderer = self.renderer.as_ref();
            let lookups = &self.lookups;
            let bar = &mut self.bestiary_ui.search;
            if !bar.bar.is_writing_text {
                return;
            }
            let next = crate::ui::search_bar::trim_last_character(&bar.bar.actual_contents);
            // `UISearchBar.SetContents` (`UISearchBar.cs:83`) trims the display
            // to the element width and writes `actualContents = _text.Text`
            // (`:111`) before OnContentsChanged.
            bar.set_contents_trimmed(&next, false, elem_rect, text_x, 0, |t| {
                Self::bestiary_search_measure(renderer, lookups, t)
            })
        };
        if !changed {
            return; // `:69` same-string no-op -> no `:84-87` OnContentsChanged
        }
        let contents = self.bestiary_ui.search.search_string.clone();
        let (sw, sh) = self.hud_screen_size();
        self.bestiary_ui
            .on_search_changed(&contents, &self.bestiary, Vec2::new(sw, sh));
        self.bestiary_selected = None;
    }

    /// The whole edited search string from `Main.GetInputText`
    /// (`UISearchBar.DrawSelf:155`): `SetContents(inputText)` →
    /// `OnSearchContentsChanged` → `UpdateBestiaryContents`, with the `:83`
    /// display trim at set time (the search-bar box rect + `_text.MinWidth`
    /// measure). A same-string write is the `:69` no-op (no rebuild, c0218).
    pub(crate) fn bestiary_search_set_text(&mut self, text: &str) {
        let (elem_rect, text_x) = self.bestiary_search_geom();
        let changed = {
            let renderer = self.renderer.as_ref();
            let lookups = &self.lookups;
            let bar = &mut self.bestiary_ui.search;
            if !bar.bar.is_writing_text {
                return;
            }
            // `UISearchBar.SetContents` (`UISearchBar.cs:83`) trims the display
            // to the element width and writes `actualContents = _text.Text`
            // (`:111`) before OnContentsChanged.
            bar.set_contents_trimmed(text, false, elem_rect, text_x, 0, |t| {
                Self::bestiary_search_measure(renderer, lookups, t)
            })
        };
        if !changed {
            return; // `:69` same-string no-op -> no `:84-87` OnContentsChanged
        }
        let contents = self.bestiary_ui.search.search_string.clone();
        let (sw, sh) = self.hud_screen_size();
        self.bestiary_ui
            .on_search_changed(&contents, &self.bestiary, Vec2::new(sw, sh));
        self.bestiary_selected = None;
    }

    /// Enter/Escape while the search bar writes — both toggle the input
    /// latch off (`UISearchBar.DrawSelf:156-164`); Escape does NOT close
    /// the screen while writing. Returns `true` when the key was consumed.
    pub(crate) fn bestiary_search_end_input(&mut self) -> bool {
        let bar = &mut self.bestiary_ui.search;
        if bar.bar.is_writing_text {
            bar.bar.toggle_taking_text();
            bar.sync_focus_border();
            true
        } else {
            false
        }
    }

    /// The physical Backspace — `Main.GetInputText` shrinks the string the
    /// same frame (`Main.cs:50793`'s handler the keyboard state feeds through).
    pub(crate) fn keyboard_backspace(&mut self) {
        if let Some(FrontScreen::Keyboard(session)) = self.front.as_mut() {
            session.state.backspace();
        }
    }

    /// `CopyTextToSign`/`CopyTextToChest` (`UIVirtualKeyboard.cs:789-796`,
    /// `:1049-1067`): the DrawSelf tail syncs the live keyboard text into
    /// `Main.npcChatText` every frame — the sign half only while the record
    /// is live (`sign >= 0 && Main.sign[sign] != null`, `:1053-1057`). The
    /// dialog draw reads `npcChatText`, so the edit shows through it.
    pub(crate) fn keyboard_sync_chat_text(&mut self) {
        let Some(FrontScreen::Keyboard(session)) = self.front.as_ref() else {
            return;
        };
        let tail = session.tail;
        let text = session.state.text.clone();
        match tail {
            KeyboardTail::SignEdit => {
                let live = self.player.as_ref().is_some_and(|p| {
                    p.sign >= 0
                        && tr_core::wld::sections::signs::get(&self.world.signs, p.sign as usize)
                            .is_some()
                });
                if live {
                    self.npc_chat_text = text; // `:1056`
                }
            }
            KeyboardTail::ChestRename => {
                self.npc_chat_text = text; // `:1065`
            }
            _ => {}
        }
    }

    /// The physical Enter — `Main.inputTextEnter && UIVirtualKeyboard.CanSubmit`
    /// fires the submit (`:763-766`); `CanSubmit` is `ValidateText`'s cached
    /// `TextIsValidForSubmit` (`:108-145`, `:585-626`), so an invalid text
    /// keeps the keyboard open, exactly like the dead Submit click. The chest
    /// context is always valid (`:615-626`'s `_editingChest` gate) and takes
    /// the direct arm: `if (_editingChest && Main.inputTextEnter) {
    /// ChestUI.RenameChestSubmit(player); IngameFancyUI.Close(); return; }`
    /// (`UIVirtualKeyboard.cs:834-838`) bypasses `Submit`/`InternalSubmit`, so
    /// the submit sound 10 (`:975`) does NOT play — `RenameChestSubmit`'s
    /// sound 12 (`ChestUI.cs:838`, c0219) plays, then `IngameFancyUI.Close()`
    /// with its default `quiet: false` plays sound 11 and sets
    /// `Main.playerInventory = true` for `KeyboardContext == 2`
    /// (`IngameFancyUI.cs:162-184`; only the Submit-click closure passes
    /// `quiet: true`, `:150-151`).
    pub(crate) fn keyboard_enter(&mut self) {
        let chest_text = match self.front.as_ref() {
            Some(FrontScreen::Keyboard(session)) if session.tail == KeyboardTail::ChestRename => {
                Some(session.state.text.clone())
            }
            _ => None,
        };
        if let Some(text) = chest_text {
            crate::chest::rename_submit(self, &text);
            // `IngameFancyUI.Close()` (default `quiet: false`,
            // `UIVirtualKeyboard.cs:837`): sound 11 (`:165-168`) and
            // `Main.playerInventory = true` (`:172-184`, KeyboardContext 2).
            self.audio.play_menu("Menu_Close");
            self.inventory_open = true;
            return;
        }
        let valid = match self.front.as_ref() {
            Some(FrontScreen::Keyboard(session)) => ui::keyboard::text_valid_for(
                &session.state.text,
                session.request.allow_empty,
                session.request.context,
            ),
            _ => return,
        };
        if valid {
            self.keyboard_submit();
        }
    }

    /// The Death-font width a large `UITextPanel` measures (`UITextPanel.cs:
    /// 126-131`), or the bitmap fallback's — the front screens' `header_w`
    /// convention (the P3 `title_width` rule).
    pub(crate) fn front_header_w(&self, text: &str) -> f32 {
        match (&self.lookups.death_font, self.renderer.as_ref()) {
            (Some(f), _) => font_width(f, text, 1.0),
            (None, Some(r)) => r.text_width(text, 1.0),
            (None, None) => 0.0,
        }
    }
    pub(crate) fn pan_camera(&mut self, dt: f32) {
        world_sim::camera::pan_camera(self, dt);
    }

    /// The front end's Play tail (`UIWorldListItem.PlayGame` → `Main.LoadWorld`,
    /// BUG-04): the selected `.wld`/`.trwld` is loaded and the whole
    /// world-derived state re-derives from it through [`App::new`]'s own body —
    /// the same construction the boot path runs, so a swapped world is
    /// indistinguishable from a booted one. The window/GPU/audio/music and the
    /// shot-capture state survive the swap (the vanilla's `LoadWorld` walks the
    /// same split: the device and the config stay, the world state reloads).
    ///
    /// The atlas is rebuilt from the new world's tile/wall usage
    /// ([`build_atlas`]) and the renderer is recreated from it — the old one
    /// holds the old atlas texture (the same recreation the boot's `loop` runs).
    /// A failed load leaves the current world untouched and returns the error,
    /// so the menu stays alive with its own world rather than a black screen.
    pub(crate) fn swap_world(&mut self, path: &Path) -> anyhow::Result<()> {
        #[cfg(test)]
        order_witness::push("swap_load_world");
        let (mut world, sections) = load_world(path)?;
        // A09-0252 — the `.wld` chest build's `Item.Prefix(byte)` re-rolls
        // (`LoadChests:2795`, `Main.rand`) must be replayed on the carried
        // live `self.rngs.global()` below; `App::new` runs them on a fresh
        // throwaway registry that the swap discards. Keep the raw records +
        // version until the carried stream is installed back.
        let replay_wld_chests = sections
            .from_wld
            .then(|| (sections.data.chests.clone(), sections.version));
        // W4-f40 DOC-SWEEP / c2281: the C# `LoadWorld` runs
        // `WorldGen.clearWorld()` (`WorldFile.cs:1977`) BEFORE `LoadWorldFlags`
        // reads the event temps back (`SetOngoingToTemps`, `:173-176`) — the
        // clear-then-restore order. The fresh `App::new` below starts from
        // cleared `world_events` and its from_wld block restores the loaded
        // temps, so no clear on the old `App` is needed (the old clear calls
        // mutated state the rebuild immediately dropped); the `LanternSky` is
        // carried across the rebuild (see the `carried_lantern_sky` take).
        // Every fallible step runs before the rebuild, so a failed swap leaves
        // the current world untouched (`WorldGen.cs:6711-6759`'s `loadFailed`
        // arm).
        let content = assets::content_dir().context("no retail Content directory")?;
        let mut static_cache = self.static_sheets.take();
        let mut fonts_cache = self.fonts_cache.take();
        #[cfg(test)]
        order_witness::push("swap_build_atlas");
        let built = build_atlas_reusing_static(
            &mut world,
            &content.join("Images"),
            &mut static_cache,
            &mut fonts_cache,
        );
        // Whatever happened, the decoded halves are carried onto the App (they
        // are world-independent, so a failed swap must not throw them away — the
        // next Play would re-decode for nothing).
        let rebuilt = match built {
            Ok(parts) => parts,
            Err(e) => {
                self.static_sheets = static_cache;
                self.fonts_cache = fonts_cache;
                return Err(e);
            }
        };
        let (atlas, new_font_atlas, lookups, atlas_stats) = rebuilt;
        // A cached font build returns no page texture (nothing was decoded), so
        // the one already uploaded rides the swap — the same keep rule as the
        // window/GPU below. A fresh build replaces it.
        let font_atlas = new_font_atlas.or_else(|| self.font_atlas.take());
        let settings = self.settings.clone();
        let shot_path = self.shot_path.clone();
        // W4-c46 — the session character survives the world swap
        // (`Main.ActivePlayerFileData` is world-independent): the fresh
        // `App::new` boots `session_draft: None`, which reset the difficulty
        // to softcore on every Play — the hardcore ghost arm needs the draft.
        let session_draft = self.session_draft.take();
        let player_name = self.player_name.clone();
        // The live pair rides the rebuild: `App::new` no longer decodes its own
        // copy, so entering a world re-uses the boot's ~645 PCM cues + the
        // wave-bank index (B17). The taken-from halves are the cheap content-
        // less defaults.
        let audio = std::mem::take(&mut self.audio);
        let music = std::mem::take(&mut self.music);
        let window = self.window.take();
        let gpu = self.gpu.take();
        let post = self.post.take();
        let noise_tex = self.noise_tex.take();
        let noir_noise_tex = self.noir_noise_tex.take();
        let dst_noise_tex = self.dst_noise_tex.take();
        let water_mask = self.water_mask.take();
        // W4-c24 seal — `Main.ActivePlayerFileData` survives `Main.LoadWorld`
        // (`Main.cs:68049-68057`: `SelectPlayer` → `data.SetAsActive` caches
        // the hydrated Player; the world load never re-opens the `.plr`).
        // The Journey per-CHARACTER state rides the App reset: the research
        // counts (`Player.creativeTracker`, `Player.cs:794` — the CharPlay
        // hydration's `load_pairs`), the three per-player powers
        // (`CreativePowerManager.LoadToPlayer`'s set, `:197-215` — Godmode 5
        // / FarPlacement 11 / SpawnRate 14), the spawn-rate slider cache and
        // the session difficulty stand-in + name. The per-WORLD powers are
        // NOT carried — `App::new` re-loads them from the new world's
        // section (`LoadFromWorld`, `CreativePowerManager.cs:139-151`).
        let carried_research = std::mem::take(&mut self.research);
        let carried_name = self.player_name.clone();
        let carried_spawn_cache = self.journey.spawn_rate_cache;
        let carried_godmode = self.creative_powers.god_mode();
        let carried_far = self.creative_powers.far_placement_range();
        let carried_spawn = self
            .creative_powers
            .slider(crate::creative::PowerId::SpawnRate);
        // The played character rides the swap (`Main.ActivePlayerFileData`
        // survives `Main.LoadWorld`): the fresh `App::new` re-reads the
        // parked `.plr` and hydrates the live Player (W4-f44 SEAL).
        let play_player = self.play_player.take();
        // a13-rng-01-2 — `Main._rngs` (`Main.cs:1393-1394`) is created once per
        // process in `Main.Initialize()` (`:6748`) and no world-load hook
        // clears it (`WorldGen.Hooks.OnWorldLoad`, `:6763-6769`, has no
        // reset), so the stage streams keep their consumed positions across a
        // swap. The fresh `App::new` would build `NamedRngs::new(world_seed)` —
        // carry the live registry (the bare-`Main.rand` `global` stand-in
        // included) so a swapped world is indistinguishable from a booted one
        // for RNG state, like the C#.
        let carried_rngs = std::mem::replace(&mut self.rngs, NamedRngs::new(0));
        // `Main.cs:6763-6765` (`OnWorldLoad`) rebuilds `AmbienceServer` (its
        // ctor pays `Main.rand.Next(600, 7200)` on the carried global stream)
        // while `SkyManager.Instance` keeps the `AmbientSky` singleton, whose
        // `_frameCounter` survives (`Reset()` is empty, `AmbientSky.cs:1421-1423`).
        let carried_ambience = std::mem::replace(
            &mut self.ambience,
            crate::ambience::Ambience::new(),
        );
        // L1-9 — `Main.tileFrame`/`tileFrameCounter` (and the animator's
        // fixed-step phase) are PROCESS state: `Initialize_AlmostEverything`
        // zeroes them once at boot (`Main.cs:8679-8680`), never on a world
        // load. The fresh `App::new` builds a zeroed animator, so carry the
        // live one across the swap or animated-tile phase restarts per Play.
        let carried_tile_anim = std::mem::replace(
            &mut self.tile_anim,
            tr_core::drawdata_anim::TileAnimator::new(),
        );
        let carried_tile_step =
            std::mem::replace(&mut self.tile_anim_step, FixedStepper::new(1.0 / 60.0, 8));
        // c20072/c20073/c20074/c20075/c20077 — the C# `LanternSky` is ONE
        // process-lifetime instance (`ScreenEffectInitializer.cs:74`) and no
        // world-load hook resets it (`SkyManager.Reset` has no caller there):
        // `_opacity`, `_lanterns`, the `_activeSkies` membership and the
        // private `_random` stream survive world changes. Carry the live sky
        // + its fixed-step phase across the rebuild like `tile_anim`.
        let carried_lantern_sky = std::mem::replace(
            &mut self.lantern_sky,
            crate::render::lantern_sky::LanternSky::new(0),
        );
        let carried_lantern_sky_step =
            std::mem::replace(&mut self.lantern_sky_step, FixedStepper::new(1.0 / 60.0, 8));
        // `Animation.Initialize` (`Main.cs:6836` in `Initialize_AlmostEverything`)
        // is process state — never re-initialised on a world load, so the
        // temporary-animation registry rides the swap like `tile_anim` (its
        // `Update` tile-type check drops stale entries on the new world).
        let carried_temporary_animations = std::mem::take(&mut self.temporary_animations);
        // c2280 — the critter-cage animator (`Main.*CageFrame`/`*CageFrameCounter`,
        // `Main.cs:66902-66972`) and `Main.critterCage` are PROCESS state too:
        // warmed up once at boot in `Initialize_TileAndNPCData2`
        // (`Main.cs:6800-6807`) and never reset on a world load. Carry the
        // live pair across the rebuild (the fresh throwaway animator is
        // replaced below).
        let carried_cages = std::mem::replace(
            &mut self.cages,
            tr_core::drawdata_cages::CritterCageAnimator::zeroed(),
        );
        let carried_critter_cage = self.critter_cage;
        // c2189 — the waterfall manager (`Main.waterfallManager`, constructed
        // once in `Main.Initialize`, `Main.cs:6751`) and its fixed-step phase
        // are PROCESS state: no world-load hook recreates or resets them.
        let carried_waterfall = std::mem::replace(
            &mut self.waterfall,
            tr_core::waterfall::WaterfallManager::new(),
        );
        let carried_waterfall_step =
            std::mem::replace(&mut self.waterfall_step, FixedStepper::new(1.0 / 60.0, 8));
        // c2189 — the renderer-lifetime RNG streams (`HitTile.rand`,
        // `TileDrawing._rand`, `LiquidRenderer._random`, the light-scanner
        // seed) are created once per process in the C# and no world load
        // resets them; the fresh `App::new` would rebuild them from the new
        // world seed, so carry the live ones across the rebuild.
        let carried_mine_crack_rng =
            std::mem::replace(&mut self.mine_crack_rng, tr_core::UnifiedRandom::new(0));
        let carried_tile_draw_rand =
            std::mem::replace(&mut self.tile_draw_rand, tr_core::UnifiedRandom::new(0));
        let carried_liquid_rand =
            std::mem::replace(&mut self.liquid_rand, tr_core::UnifiedRandom::new(0));
        let carried_light_rng_seed = self.light_rng_seed;
        // c2282 — the process-global animation clocks/colour oscillators:
        // `Main.GlobalTimeWrappedHourly` rides the process-lifetime gameTime
        // (`Main.cs:17120`) and `DiscoR/G/B`/`DiscoStyle`, `masterColor(_Dir)`,
        // `martianLight(_Dir)` are statics initialised once per process
        // (`Main.cs:1042`/`:1330`/`:1334`), never reset by `LoadWorld`.
        // A09-0069 — process-lifetime clocks/animation state no `LoadWorld`
        // hook resets: `Main.GlobalTimeWrappedHourly` rides the process
        // gameTime (`Main.cs:17120`), so its anchor must survive the rebuild
        // (a fresh `None` anchor would overwrite the carried `anim_time` with
        // ~0 on the first frame); `Main.timeForVisualEffects` (`Main.cs:1280`,
        // `:17437-17439`) keeps counting across world loads;
        // `Main._ambientWindSys` (`Main.cs:2491`, `:18091`) and
        // `Main.musicPitch` (`Main.cs:778`) are statics never reset by
        // `WorldFile.LoadWorld`.
        let carried_anim_clock_anchor = self.anim_clock_anchor;
        let carried_time_for_visuals = self.time_for_visuals;
        let carried_ambient_wind = std::mem::replace(
            &mut self.ambient_wind,
            crate::world_sim::ambient_wind::AmbientWindSystem::new(0),
        );
        let carried_music_pitch = self.music_pitch;
        let carried_anim_time = self.anim_time;
        let carried_disco = self.disco;
        let carried_disco_style = self.disco_style;
        let carried_master_color = self.master_color;
        let carried_master_color_dir = self.master_color_dir;
        let carried_martian_light = self.martian_light;
        let carried_martian_light_dir = self.martian_light_dir;
        // c2283 — the process-static UI state (`Main.mapStyle`,
        // `Main.hideUI`, `Main.drawDiag`, `Main.showFrameRate` and the
        // `releaseMapStyle` latch): only the input handlers write them, and
        // `LoadWorld` never resets them.
        let carried_map_style = self.map_style;
        let carried_release_map_style = self.release_map_style;
        let carried_hide_ui = self.hide_ui;
        let carried_draw_diag = self.draw_diag;
        let carried_show_frame_rate = self.show_frame_rate;
        // c2281 — every fallible step has succeeded; the fresh `App::new`
        // below starts with cleared `world_events` and then restores the
        // loaded temps (the C# clear-then-restore order), so the old `App`'s
        // world_events need no clear (it was immediately dropped by the
        // rebuild).
        // The fresh App carries the new world's state (clouds, sky, stars,
        // player, npcs, town rooms, chests, liquids, rain, wind, atmo,
        // bestiary, the loader pins) exactly as App::new built it at boot.
        // c2286 — `Main.ActivePlayerFileData` survives the world swap
        // (`PlayerFileData._playTime`/`_timer`, `PlayerFileData.cs:143-203`):
        // fold the running session's elapsed time into the base before the
        // rebuild so the fresh `App::new`'s re-read `.plr` does not drop it.
        // A09-0009 — only while the SAME character stays active: selecting a
        // different card replaces `ActivePlayerFileData` (`SelectPlayer` →
        // `SetAsActive`, `Main.cs:68049-68057`), so the new character's own
        // `.plr` play time (`Player.cs:55874-55881`) loaded by `App::new`
        // must win over the previous character's tick base.
        let carried_play_time_owner = play_player.is_some()
            && self.loaded_player_path.is_some()
            && self.loaded_player_path == play_player;
        let carried_play_time_ticks = if carried_play_time_owner {
            self.play_time_base_ticks
                + self
                    .play_time_started
                    .take()
                    .map_or(0, |t| (t.elapsed().as_nanos() / 100) as i64)
        } else {
            self.play_time_started = None;
            self.play_time_base_ticks
        };
        // A09-0076/A09-0077 — tell the fresh `App::new` this is a `swap_world`
        // rebuild (boot-only auto-join must not re-arm) and whether the old App
        // was parked in Host & Play (`menu_server`: the `Main.netMode == 0`
        // TorchGod load derivation must not fire; `start_hosting` assigns the
        // Host role right after the swap).
        let swap_hosting_intent = self.menu_server;
        SWAP_NEW.with(|c| c.set((true, swap_hosting_intent)));
        #[cfg(test)]
        order_witness::push("swap_app_new");
        *self = App::new(
            settings,
            world,
            sections,
            path.to_path_buf(),
            atlas,
            font_atlas,
            lookups,
            atlas_stats,
            play_player,
            audio,
            music,
        );
        SWAP_NEW.with(|c| c.set((false, false)));
        if carried_play_time_owner && self.loaded_player_path.is_some() {
            self.play_time_base_ticks = carried_play_time_ticks;
        }
        // W4-c24 seal — the carried per-character halves land back (the
        // `ActivePlayerFileData` survival above). The per-player powers
        // overwrite ONLY their three registry rows; every per-world row
        // keeps the new world's loaded state.
        self.research = carried_research;
        self.tile_anim = carried_tile_anim;
        self.tile_anim_step = carried_tile_step;
        self.lantern_sky = carried_lantern_sky;
        self.lantern_sky_step = carried_lantern_sky_step;
        self.temporary_animations = carried_temporary_animations;
        self.cages = carried_cages;
        self.critter_cage = carried_critter_cage;
        self.waterfall = carried_waterfall;
        self.waterfall_step = carried_waterfall_step;
        self.mine_crack_rng = carried_mine_crack_rng;
        self.tile_draw_rand = carried_tile_draw_rand;
        self.liquid_rand = carried_liquid_rand;
        self.light_rng_seed = carried_light_rng_seed;
        self.anim_time = carried_anim_time;
        self.anim_clock_anchor = carried_anim_clock_anchor;
        self.time_for_visuals = carried_time_for_visuals;
        self.ambient_wind = carried_ambient_wind;
        self.music_pitch = carried_music_pitch;
        self.disco = carried_disco;
        self.disco_style = carried_disco_style;
        self.master_color = carried_master_color;
        self.master_color_dir = carried_master_color_dir;
        self.martian_light = carried_martian_light;
        self.martian_light_dir = carried_martian_light_dir;
        self.map_style = carried_map_style;
        self.release_map_style = carried_release_map_style;
        self.hide_ui = carried_hide_ui;
        self.draw_diag = carried_draw_diag;
        self.show_frame_rate = carried_show_frame_rate;
        self.player_name = carried_name;
        self.journey.spawn_rate_cache = carried_spawn_cache;
        self.creative_powers.set(
            crate::creative::PowerId::Godmode,
            crate::creative::PowerState::Toggle(carried_godmode),
        );
        self.creative_powers.set(
            crate::creative::PowerId::FarPlacementRange,
            crate::creative::PowerState::Toggle(carried_far),
        );
        self.creative_powers.set(
            crate::creative::PowerId::SpawnRate,
            crate::creative::PowerState::Slider(carried_spawn),
        );
        // The fresh manager loaded its conditions in `App::new`; re-bind its
        // `_savePath` (`AchievementManager.cs:41-55`) exactly as boot did.
        self.bind_achievements_save_path();
        // a13-rng-01-2 — the per-process stage streams land back (the C#
        // `Main._rngs` never restarts on a world load).
        self.rngs = carried_rngs;
        // A09-0155 — live streams keep their positions, but the registry's
        // seed for streams first created AFTER the swap must be the new
        // world's seed (the a13-rng-01-1 world-seed rule; a fresh world
        // re-seeds `Main.rand` at `WorldGen.cs:11170`), not the boot
        // sentinel world's 0.
        self.rngs.set_world_seed(self.world.seed as i32);
        // A09-0072 — same replay discipline as c2336 below: `App::new` drew
        // `cloud_bg_active` (`WorldFile.cs:2170`, `LoadWorldFlags`) and
        // `weather_counter` (`:777`, load tail) on `global()` of the fresh
        // throwaway registry the line above discarded, so replay both on the
        // carried bare stream in C# order (flags roll, then tail counter)
        // before `setFireFlyChance` (`:781`).
        self.cloud_field.cloud_bg_active =
            -self.rngs.global().next_range(8640, 86400) as f32;
        // A09-0252 — `LoadChests:2795` `item.Prefix(reader.ReadByte())` runs
        // inside `LoadWorld_Version2` (`:727` → `:1807`) on the live bare
        // `Main.rand` (`Item.cs:522`), i.e. after the `LoadWorldFlags` cloud
        // roll and BEFORE the `:777` weather counter. Replay the chest build
        // on the carried stream in that order (pre-88 files use the raw old
        // loader, `:3890-3930`, which still pays `Item.Prefix` at `:3926`).
        if let Some((records, version)) = replay_wld_chests.as_ref() {
            let loaded = if *version >= 88 {
                let mut loaded = crate::chest::from_wld_with_rng(records, self.rngs.global());
                if *version < 115 {
                    crate::chest::fix_dresser_chests(&mut loaded, &self.world);
                }
                loaded
            } else {
                crate::chest::from_wld_v1_with_rng(records, self.rngs.global())
            };
            // With `TR_CHEST` off the store is exactly the file's chests, so
            // the replay replaces `App::new`'s throwaway-stream store wholesale
            // (the re-rolled prefixes now match the live stream); the
            // screenshot fixture keeps its `App::new` store untouched.
            if !crate::env::chest_fixture() {
                self.world_chests = loaded;
            }
        }
        self.cloud_field.weather_counter = self.rngs.global().next_range(3600, 18000);
        // c2336 — `WorldFile.cs:781` `NPC.setFireFlyChance()` draws from the
        // LIVE process `Main.rand` (`WorldGen.cs:4349` `genRand => Main.rand`;
        // `LoadWorld` runs outside every `SwapRandom`). The `App::new`
        // pre-ambience call ran on `global()` of the fresh throwaway registry
        // that the line above discarded, so replay the roll on the carried
        // `global()` stream (same world state, same result) — A09-0070/A09-0078:
        // one bare-stream advance per load, before the carried ambience draw,
        // matching cold boot and the C#.
        crate::world_sim::clock::set_firefly_chances(
            &mut self.world,
            self.rngs.global(),
        );
        // `Main.cs:6763-6765` (`OnWorldLoad`) reconstructs `AmbienceServer`
        // (ctor draw `ResetSpawnTime` on the carried global stream) while the
        // `AmbientSky` singleton keeps its `_frameCounter` (`Reset()` empty).
        let tenth = self
            .world
            .seeds
            .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let ambience = carried_ambience.rearmed_at_world_load(self.rngs.global(), tenth);
        self.ambience = ambience;
        self.window = window;
        self.gpu = gpu;
        // `audio`/`music` went into the `App::new` call above (B17).
        self.post = post;
        self.noise_tex = noise_tex;
        self.noir_noise_tex = noir_noise_tex;
        self.dst_noise_tex = dst_noise_tex;
        self.water_mask = water_mask;
        self.shot_path = shot_path;
        self.session_draft = session_draft;
        self.player_name = player_name;
        // `App::new` builds fresh `None` caches; the decoded halves ride the swap
        // so the next Play is fast too (both are world-independent).
        self.static_sheets = static_cache;
        self.fonts_cache = fonts_cache;
        // `UIWorldListItem.PlayGame` -> `Main.LoadWorld` leaves the game menu
        // (`Main.gameMenu = false`): the fresh `App::new` boots the legacy menu
        // (the boot default), so the launch state is restored here — the same
        // tail the net client install does (`client_install_world`). Without it
        // the select-world Play loaded the world and then drew the lobby over
        // it instead of entering the world (BUG-21).
        // D4-A2: `playWorldCallBack` loads the explored map right after the
        // world (`WorldGen.cs:6763`), so a world entered through the menu
        // restores its `.map` too (the boot path calls this in `main.rs`).
        self.load_map();
        self.enter_loaded_world();
        // W4-g24 — `playWorldCallBack`'s tail (`WorldGen.cs:6789`):
        // `SoundEngine.PlaySound(11)` after the spawn (`:6840`) — the
        // world-enter close cue. Case 11 (`LegacySoundPlayer.cs:760-768`)
        // draws NOTHING; the 2D play rides no RNG stream. The net client
        // install (`client_install_world`) is the S2c world-state path, not
        // `playWorld` — it keeps its own silence.
        self.audio.play_menu("Menu_Close");
        // `loop`'s boot block (`loop.rs:88-100`): the camera lands on the
        // world's spawn and the zoom on the setting, before the first frame.
        self.camera = Vec2::new(
            self.world.width as f32 * TILE_PX * 0.5,
            self.world.spawn_y as f32 * TILE_PX,
        );
        if let Some((x, y)) = crate::env::camera_pin() {
            self.camera = Vec2::new(x * TILE_PX, y * TILE_PX);
        }
        self.zoom = self.settings.zoom.clamp(1.0, 2.0);
        if let Some(z) = crate::env::zoom_pin() {
            // Main.cs:17083-17087 — vanilla GameZoomTarget clamps to 1.0..2.0;
            // TR_ZOOM must not widen it (S1-B-5).
            self.zoom = z.clamp(1.0, 2.0);
            self.zoom_pinned = true;
        }
        // The renderer rides the new atlas texture (the dye-param table is
        // static vanilla data, re-uploaded like the boot's).
        if let Some(gpu) = self.gpu.as_ref() {
            if let Some(atlas) = self.atlas.as_ref() {
                let mut renderer = SpriteRenderer::new(gpu, atlas, 8, self.font_atlas.as_ref());
                renderer.set_dye_params(
                    gpu,
                    &crate::dye::dye_params()
                        .iter()
                        .map(|p| tr_render::sprite::DyeParam {
                            mode: p.mode,
                            sat: p.sat,
                            _pad: p._pad,
                            color: p.color,
                            secondary: p.secondary,
                        })
                        .collect::<Vec<_>>(),
                );
                self.renderer = Some(renderer);
            }
        }
        Ok(())
    }
}

thread_local! {
    /// A09-0076/A09-0077/A09-0079 — `(in_swap_rebuild, hosting_intent)` set by
    /// `swap_world` around its `App::new` rebuild. `in_swap_rebuild` keeps the
    /// launch `-j`/`-join` auto-join a boot-only intent (a world swap must not
    /// bounce back to the character select); `hosting_intent` is the old App's
    /// `menu_server` (Host & Play) so the fresh App's constructor skips the
    /// `Main.netMode == 0` load-time derivations (the hosting role is assigned
    /// right after the swap in `start_hosting`).
    static SWAP_NEW: std::cell::Cell<(bool, bool)> = const { std::cell::Cell::new((false, false)) };
}

impl App {
    /// Assembles the `App` from the loaded world and the built atlas — the
    /// entity/session half of the startup: the render assets, the starting
    /// player and slimes, the inventory and the persisted session, the debug
    /// env hooks, the menu/network/map setup and the `TR_UI` preset.
    ///
    /// `settings` is the master copy, read once by `main` (`Settings::load`,
    /// the read-once rule); the menu receives a clone so its edits park here on
    /// close (`close_menu`/`park_menu`).
    ///
    /// `chests` is the world save's v7 chest record list (`load_world` →
    /// `save::load`), M6-SAVE-1b's load-side twin of [`App::save_world`]: each
    /// record re-stocks a store entry at its anchor, winning over the load-time
    /// loot re-roll (the vanilla stocks the `Chest` objects inline with the
    /// placement, so the re-roll only fills the tiles a save never came from).
    pub(crate) fn new(
        settings: settings::Settings,
        world: World,
        sections: WorldSections,
        world_path: PathBuf,
        atlas: Atlas,
        font_atlas: Option<tr_render::FontAtlas>,
        lookups: assets::Lookups,
        atlas_stats: (u32, u32, usize, usize),
        play_player: Option<PathBuf>,
        audio: audio::Audio,
        music: audio::MusicSystem,
    ) -> App {
        let mut world = world;
        let (swap_rebuild, hosting_swap) = SWAP_NEW.with(|c| c.get());
        // Only a world read from an existing file runs
        // `WorldFile.cs:761-762`/`:2142-2147` (the weather re-arm, the
        // cloudBGActive re-roll, the numClouds/wind restore). A `.trwld` load
        // reports `version = 0`, so the explicit `loaded` flag (not the
        // version) is the discriminator.
        let world_was_loaded = sections.loaded;
        // A09-0072 — `NamedRngs` is built before the cloud load rolls: both
        // `WorldFile.cs:2170` (`cloudBGActive`, the `LoadWorldFlags` draw) and
        // `:777` (`weatherCounter`, the `LoadWorld` tail draw) read
        // `WorldGen.genRand`, which is the bare `Main.rand` (`WorldGen.cs:4349`)
        // — the load runs outside every `SwapRandom`, so they draw on the
        // port's bare-`Main.rand` stand-in `rngs.global()`.
        let mut rngs = NamedRngs::new(world.seed as i32);
        let mut cloud_field = crate::cloud::CloudField::new(world.seed);
        // a17-cld-01-2: a FRESH world carries `RandomizeWeather`'s
        // `genRand.Next(10, 200)` roll on `World.num_clouds` (stamped by
        // `worldgen::pipeline::reset_genvars`); seed the deck from it instead
        // of the ctor's 200. A loaded world overwrites it below.
        // A09-0071 — the no-world front-end sentinel (`load_world("")` builds
        // `World::new("", 8401, 2401)` with the default `num_clouds == 0`) is
        // not a generated world: copying its 0 emptied the title-screen sky.
        // Keep the ctor's 200 (`Main.cs:1358`, `:11179` `numClouds =
        // rand.Next(200)`; docs/ANALYSIS.md:3394).
        if !is_front_end_world_path(&world_path) {
            cloud_field.num_clouds = world.num_clouds.max(0);
        }
        // W4-g70: snapshot the forest styles before `world` moves into the
        // struct literal — the live hill ids seed from them.
        let forest_styles = world.forest_bg_styles;
        let sky = make_sky_assets(&atlas, &world);
        let stars = crate::star_field::StarField::new(world.seed);
        let player_assets = make_player_assets(&atlas);
        let npc_assets = make_npc_assets(&atlas);
        let player_enabled = !crate::env::no_player();
        let mut player = player_enabled.then(|| Player::spawn(&world));
        // W4-f44 SEAL — the character-load hydration (`Main.SelectPlayer`
        // → `data.SetAsActive`, `Main.cs:68049-68057`; research/132 §2c's
        // precedence: character-load FIRST, the sidecar restore SECOND,
        // sidecar wins as the newer state). The played card's `.plr`
        // re-reads through the full walk and its per-player state lands
        // on the live Player; a failed read keeps the fresh spawn (the
        // C# `GetFileData` null-skip shape, `Player.cs:55862-55881`).
        let mut loaded_character: Option<crate::player_file::PlayerFile> = None;
        // `Main.rand` stand-in for the `.plr` load's `Item.Prefix(byte)`
        // re-rolls (`Item.cs:522`, `:558-568`): the bare `NamedRngs::global`
        // stream built at the top of this function (lazily — `NamedRngs::new`
        // draws nothing) so a rejected saved prefix consumes its draws in the
        // C# order: `SelectPlayer`'s `.plr` load first, then the
        // `LoadWorldFlags` cloud roll below, then chests, then ambience
        // (A09-0072). An accepted prefix (every vanilla file) takes no draw.
        if let (Some(path), Some(p)) = (play_player.as_ref(), player.as_mut()) {
            match crate::player_file::read_player_file_with_rng(path, rngs.global()) {
                Ok(file) => {
                    p.hydrate_from_file(&file);
                    // a13-216 — the `.plr` loadout block (`Player.cs:56444-56452`)
                    // is not part of `hydrate_from_file`'s scope; map it here.
                    apply_file_loadouts(p, &file);
                    // A09-0002 — the four banks (`Player.cs:56175-56224`) are
                    // restored alongside the equip hydration; the sidecar
                    // below has no bank block, so the `.plr` is their owner.
                    apply_file_banks(p, &file);
                    // a20-s06-1: the tax purse rides the CHARACTER file
                    // (`Player.cs:55993` `newPlayer.taxMoney = fileIO.
                    // ReadInt32()` — the read half of `:55511`'s write), while
                    // the port's live purse is `World::tax_money`
                    // (`tr-core/src/world.rs:910`), the field the collector's
                    // tick (`Player.cs:24314-24329`) and the `shop` payout read.
                    // Seed it from the played `.plr` so a reload keeps the gold
                    // the save wrote (`saveglue.rs`'s `PlayerFileWrite`).
                    world.tax_money = file.tax_money;
                    // c3652 / A09-0073 — `Player.FindSpawn` (`Player.cs:55315-55332`):
                    // the loaded `.plr`'s own spawn rows (`spX/spY/spI/spN`) are the
                    // ONLY bed-spawn source for this character. Always replace the
                    // port's world-side `World::bed_spawn` (the `.trwld` v5 tail may
                    // hold another character's bed) with the matching row, or clear
                    // it (`SpawnX = SpawnY = -1`) when the character has no row for
                    // this world — never inherit a stale bed.
                    world.bed_spawn = file
                        .spawn_points
                        .iter()
                        .find(|(_, _, id, name)| *id == world.world_id && *name == world.name)
                        .map(|&(x, y, _, _)| (x, y));
                    // The `.plr` LOOK (`Player.cs:55882` hair, `:55937`
                    // skinVariant, `:56003-56009` the seven RGB colours).
                    // `hydrate_from_file` keeps the stat block
                    // only, so the appearance lands here — the live Player is
                    // the played character, not the fresh spawn's default.
                    p.hair = file.hair;
                    p.hair_color = file.hair_color;
                    p.skin_variant = file.skin_variant;
                    p.eye_color = rgba_from_rgb(file.eye_color);
                    p.under_shirt_color = rgba_from_rgb(file.undershirt_color);
                    loaded_character = Some(file);
                }
                Err(e) => {
                    // A09-0073 — a failed read leaves the fresh-spawn body with no
                    // spawn rows (`Player.cs:55315-55332`: `FindSpawn` yields
                    // SpawnX = -1), so a world-side bed saved into `.trwld` v5 for
                    // another character must not be inherited.
                    world.bed_spawn = None;
                    log::warn!("character load failed: {e}");
                }
            }
        }
        // D5-15 / A09-0072 — `WorldFile.cs:2142-2173` (`LoadWorldFlags`, read
        // after `SelectPlayer`'s `.plr` load and before `LoadChests`): sync
        // numClouds and re-roll the overcast countdown (`:2170`) on the bare
        // `Main.rand` stream `rngs.global()`, in C# stream order.
        if world_was_loaded {
            cloud_field.load_from_world(&world, rngs.global());
        }
        // c12990 — `Player.Spawn`'s `teamBasedSpawnsSeed` arm
        // (`Player.cs:37975-37977`): the team (and the world's `.plr` bed row
        // seeded just above) are known only now, so re-pick the join position:
        // a valid bed still wins, else the team's extra-spawn anchor while the
        // `TEAM_BASED_SPAWNS` seed is on.
        // A09-0011 — the `FindSpawn` → `CheckSpawn` → `Spawn_SetPosition`
        // order (`Player.cs:37918-37923`, `:37969-37973`, `:55315-55332`):
        // `Player::spawn` above ran BEFORE the char file's spawn row seeded
        // `world.bed_spawn`, so a `.plr` bed record was ignored and the body
        // stayed on the world spawn. Re-place it on the validated bed; an
        // invalid/absent bed keeps the team/world pick.
        if let Some(p) = player.as_mut() {
            let bed = world.bed_spawn.filter(|&(bx, by)| {
                crate::world_sim::editing::bed_spawn_valid(&world, bx, by).is_ok()
            });
            if let Some((bx, by)) = bed {
                let (px, py) = (
                    bx as f32 * TILE_PX + 8.0 - p.width * 0.5,
                    by as f32 * TILE_PX - p.height,
                );
                p.x = px;
                p.y = py;
                p.prev_x = px;
                p.prev_y = py;
                // The position-derived fields `Player::spawn`'s struct literal
                // set from the world-spawn pick (`Player.cs:37987-37995`:
                // `ResetFallDamage`, the social-shadow reseed, `oldPosition =
                // position + BlehOldPositionFixer`).
                p.old_x = px;
                p.old_y = py - 1.0;
                p.shadow_pos[0] = Vec2::new(px, py);
                p.shadow_pos[1] = Vec2::ZERO;
                p.shadow_pos[2] = Vec2::ZERO;
                p.reset_fall_damage();
                // The `Player::spawn` fallback's queued world-spawn area clear
                // does not belong to the bed landing (`SpawnX >= 0` takes no
                // `Spawn_ForceClearArea`, `Player.cs:37969-37973`).
                let _ = p.take_force_clear();
            } else {
                if !p.apply_team_spawn_position(&world) {
                    p.apply_world_spawn_position(&world);
                }
            }
        }
        // a15-plr07-3 — `PlayerFileData.GetPlayTime` (`IO/PlayerFileData.cs:
        // 172-178`): `_playTime + _timer.Elapsed` while the timer runs.
        // c2286 — `StartPlayTimer` fires at `Player.Spawn(SpawningIntoWorld)`
        // (`Player.cs:38039-38046`), not at boot or in the `swap_world`
        // rebuild: the timer starts in `enter_loaded_world` and the per-frame
        // `UpdatePlayTimer` pause/resume rides `frame.rs`. The port keeps the
        // loaded `.plr` value as the base and an `Instant` while running;
        // `saveglue.rs` writes the sum (`Player.cs:55477`).
        let play_time_base_ticks = loaded_character.as_ref().map_or(0, |f| f.play_time_ticks);
        let play_time_started: Option<std::time::Instant> = None;
        // A09-0009/A09-0010 — the `.plr` the live body was hydrated from
        // (`Main.ActivePlayerFileData` stand-in); `None` when the read failed.
        let loaded_player_path = if loaded_character.is_some() {
            play_player.clone()
        } else {
            None
        };
        let mut npcs = Vec::new();
        // The town rooms (`WorldGen.TownManager`, world-file section 9): built
        // from the loaded section so the home re-validation below can consult
        // them, and carried onto the App so the save writes them back. An empty
        // store for the generated worlds — `M4-TOWN-1`'s rooms wait for their
        // own follow-up, the `.wld` store is this phase's.
        let mut town_rooms = if sections.from_wld {
            crate::town::TownRooms::from_wld_rooms(&sections.data.town_rooms)
        } else {
            // v28: `SaveTownManager` (`WorldFile.cs:3447-3451`) — the native
            // `.trwld` carries its own room triples now.
            crate::town::TownRooms::from_wld_rooms(&sections.native.town_rooms)
        };
        // `Main.Initialize_Entities` allocates EMPTY NPC slots
        // (`Main.cs:6981-6985`); vanilla spawns no hostile NPC at boot — the
        // loaded section (`LoadNPCs`) and the spawner (`NPC.UpdateSpawn`/
        // `SpawnNPC`) are the only entry routes. The old early-spawn block
        // (three slimes/zombies/eyes beside the player) had no C# counterpart.
        let follow_player = player.is_some() && !crate::env::cam_set() && !crate::env::pan_set();
        // c2294 — the aggregate purse: a played `.plr`'s money is its coin
        // stacks (`Player.cs:56067-56090` loads inventory slots 50-53), so
        // derive `App.coins` from the file; the sidecar is only the file-less
        // session's store (restored below).
        let mut coins = loaded_character.as_ref().map_or(0u64, |file| {
            file.inventory
                .iter()
                .skip(INV)
                .take(crate::inv::COINS)
                .map(|&(kind, stack, _)| {
                    u16::try_from(kind).map_or(0, |k| {
                        crate::registry::coin_value(k).saturating_mul(stack.max(0) as u64)
                    })
                })
                .sum()
        });
        // The bestiary kill pairs, restored from the sidecar below.
        let mut loaded_kills: Vec<(String, i32)> = Vec::new();
        // The achievement condition states, restored from the port's own
        // `achievements.trdat` (the Rijndael+BSON vanilla format is the
        // documented M6-ACH-1 deviation).
        let mut loaded_achievements = achievements::AchievementManager::registry();
        if let Some(path) = tr_core::save::achievements_path() {
            achievements::load(&path, &mut loaded_achievements);
        }
        // `Player.armor[0..20]`'s full v12 `type prefix favorited` rows
        // (`Player.cs:55535-55540`), restored from the sidecar below (c12847/
        // c12848: the sidecar v12 triples are applied, not just the 3 kinds).
        let mut armor_slots = [persist::EquipSlotSave::default(); crate::inv::ARMOR];
        // `Player.dye[0..10]`'s full v12 `type prefix favorited` rows
        // (`Player.cs:55541-55546`), same restore path.
        let mut dye_slots = [persist::EquipSlotSave::default(); crate::inv::DYE];
        // The live equip set's share word (sidecar v7); older sidecars load 0.
        // The stored sets + index ride the Player directly in the restore below.
        let mut loaded_share_flags = 0u32;
        // A09-0377 — the v14 sidecar's grid favorite bits for a file-less
        // restore (`App.favorite_slots`; a played `.plr` owns `inv_favorites`).
        let mut loaded_favorite_slots: Vec<usize> = Vec::new();
        // `UICharacterCreation.SetupPlayerStatsAndInventoryBasedOnDifficulty`
        // (`UICharacterCreation.cs:1713-1762`) — the canonical fresh kit lives
        // on `Player::starter_inventory` and is difficulty-aware (a4 review
        // P2 #3). The hydrated Player's difficulty is the best-known fallback
        // for a file-less session; a readable `.plr` overwrites this below.
        let fallback_difficulty = player.as_ref().map_or(0, |p| p.difficulty);
        // File-less session: no character-creation stream exists yet, so the
        // starter-kit prefix rolls use a fixed local stream (the real
        // creation path in `session.rs` passes its live rng).
        let mut boot_prefix_rng = tr_core::unified_random::UnifiedRandom::new(0);
        let mut inventory: [ItemSlot; INV] =
            crate::player::Player::starter_inventory(fallback_difficulty, &mut boot_prefix_rng);
        // The played card's `.plr` IS the character's inventory
        // (`Player.LoadPlayer`'s 58-slot walk, `Player.cs:56067-56090`; the
        // port keeps the 10x5 grid here and coins/ammo in `EquipSlots`). A
        // `.plr`-backed session never keeps the boot kit — no dirt/stone/
        // torch/shuriken beside the created character's tools.
        if let Some(file) = loaded_character.as_ref() {
            for (slot, &(kind, stack, prefix)) in inventory.iter_mut().zip(file.inventory.iter()) {
                *slot = plr_inventory_slot(kind, stack, prefix);
            }
        }
        if is_native_trwld(&world_path) {
            // a15-persist01-1/02-7 — the player state sidecar is
            // character-scoped: the active `.plr` folder keys it
            // (`Player.cs:55440-55471`); the world-adjacent file is only the
            // file-less (no parked character) fallback. A played character
            // whose per-character sidecar is missing must not inherit the
            // world-adjacent file-less session state (the C# keeps the whole
            // player state in the `.plr`, `Player.cs:55943-55950`; c0221).
            let saved_state = match play_player.as_deref() {
                Some(plr) => persist::load_for_player(&world_path, plr),
                None => persist::load(&world_path),
            };
            if let Some(saved) = saved_state {
                if let Some(p) = player.as_mut() {
                    if !player::collides_player(&world, saved.x, saved.y) {
                        p.x = saved.x;
                        p.y = saved.y;
                    }
                    // W4-g88 — the v7 SUPERSET block (the persist.rs
                    // module header's contract, the g89 reconciliation):
                    // the life pair (`Player.Deserialize`'s `statLifeMax`
                    // read + 500 clamp, `Player.cs:55943-55948`), the mana
                    // pair (`:55950-55954`, clamp 200) and g89's aegis
                    // flag (write `:55505`, read `:55980`). The permanent
                    // caps survive the
                    // session. Applied BEFORE the hp clamp below so a
                    // saved 405-life character keeps its 405 hp. Older
                    // sidecars (None/false) keep the fresh defaults.
                    // p02510 — the shared apply helper (below the file-loadout
                    // helper) so the crystals round-trip witness pins this
                    // exact order rather than a copy.
                    apply_saved_permanent_maxima(p, &saved);
                    // a13-217 — `Player.statMana` (`Player.cs:55949`, the
                    // `:55955-55958` 400 clamp already applied by the reader,
                    // `persist.rs:668-671`): the sidecar's live pool token,
                    // clamped to the effective max the pair above set. It
                    // lands before the `.plr` re-apply at the block tail, so
                    // a played character ends on the `.plr` statMana while a
                    // file-less session keeps the saved pool.
                    if let Some(mana) = saved.mana {
                        p.mana = mana.clamp(0, p.mana_max.max(0));
                    }
                    p.used_aegis_fruit = saved.used_aegis_fruit;
                    // W4-g89b fold: the Gummy Worm rides the unlock line's
                    // SECOND token (`Player.cs:55508` write / `:55983` read; the +3 fishing row
                    // `:12857-12860` — player.rs's S1-P-i35 consumer reads
                    // the flag). Older sidecars load false.
                    p.used_gummy_worm = saved.used_gummy_worm;
                    // W4-g89c fold: the Ambrosia rides the unlock line's
                    // THIRD token (v9, `Player.cs:55509` write / `:55984` read; the speed row
                    // `:12861-12866` stays g89c's). Older sidecars load
                    // false.
                    p.used_ambrosia = saved.used_ambrosia;
                    // W4-g88 v10 fold (the crystal tokens 4/5/6, g90b
                    // `e76ee133` / a6 `f23385e5`): the Aegis Crystal
                    // (`Player.cs:55504` write / `:55979` read; the +0.2 life-regen row
                    // `:19113-19116`), the Arcane Crystal (`:55506`; the
                    // mana rows `:19430-19433`/`:19453-19456`) and the
                    // Galaxy Pearl (`:55507`; the +0.03 luck
                    // `:29142-29145` — `update_luck` mirrors the flag
                    // into `LuckState`). The consumers stay g90b/a6's;
                    // this branch restores the carriers. Older sidecars
                    // (v9 three-token lines) load all three false.
                    p.used_aegis_crystal = saved.used_aegis_crystal;
                    p.used_arcane_crystal = saved.used_arcane_crystal;
                    p.used_galaxy_pearl = saved.used_galaxy_pearl;
                    // W4-g90 fold: the permanent artisan-loaf unlock rides
                    // the superset's FOURTH post-dye line
                    // (`Player.ateArtisanBread`, `Player.cs:2048`; vanilla
                    // persists it in the `.plr`, `:55502` write / `:55969` read). Older
                    // sidecars load false. The +4 crafting reach consumer
                    // (`craft.rs::tile_reach`, `:35671`) reads the flag.
                    p.ate_artisan_bread = saved.ate_artisan_bread;
                    // W4-g88 v11 fold (the f33 torch pair, `8a000407`):
                    // the Torch God's Favor permanent unlock rides the
                    // superset's LAST post-dye line (`Player.cs:55500` write /
                    // `:55965` read, gate 229) so the biome torches resume
                    // with the character. The builder toggle half
                    // restores through the UsingBiomeTorches setter
                    // (`builderAccStatus[11]`, `:3960-3963`). The use
                    // arm (5043) + conversion consumers stay f33's.
                    // Older sidecars load false/false.
                    p.unlocked_biome_torches = saved.unlocked_biome_torches;
                    p.set_using_biome_torches(saved.using_biome_torches);
                    // The loadout block (sidecar v7, the g55 fold
                    // `d2210b91`): the stored sets + index ride the Player
                    // (`Player.cs:3200-3207`); the live share word rides
                    // the App below. Older sidecars load empty/0.
                    p.loadouts = saved.loadouts;
                    p.current_loadout_index = saved.current_loadout_index;
                    loaded_share_flags = saved.equip_share_flags;
                    p.hp = saved.hp.clamp(0, p.max_hp.max(1));
                    // W4-g87 — the Demon Heart / Super Cart permanent unlocks
                    // ride the sidecar's v7 `dh` line (the `.plr` halves are
                    // f44's lane). The slot-8 gate (`player.rs:4880`) and the
                    // Super Cart ride (`player.rs:9500`) consume the flags.
                    p.extra_accessory = saved.extra_accessory;
                    p.unlocked_super_cart = saved.unlocked_super_cart;
                    // c12883: the super-cart enable toggle rides the `dh`
                    // line's third token (C# BitsByte bit 1, save
                    // `Player.cs:55638-55642` / load `:56436-56438`); older
                    // sidecars load the ctor default true (`:2038`).
                    p.enabled_super_cart = saved.enabled_super_cart;
                    // c2294 — the sidecar purse is the file-less session's
                    // store; a played `.plr` already derived `coins` from its
                    // coin stacks above (never overwritten by a stale sidecar).
                    if loaded_character.is_none() {
                        coins = saved.coins;
                    }
                    // A played `.plr` owns the armour/dye rows: `Deserialize`
                    // reads the whole 20-slot armour array + 10 dyes
                    // (`Player.cs:56032-56062`), while this sidecar mirror
                    // carries the full v12 `type prefix favorited` triples
                    // (`Player.cs:55535-55546`). Applying it over the hydrated
                    // file would drop the file's prefixes/favorited rows, so
                    // only a file-less session restores the mirror (c12847/
                    // c12848: all 20 armor + 10 dye rows, with prefix + fav).
                    if loaded_character.is_none() {
                        armor_slots = saved.armor_slots;
                        dye_slots = saved.dye_slots;
                    }
                    // c12848: the v12 per-slot `favorited` bits fold into the
                    // live share word for the file-less restore.
                    if loaded_character.is_none() {
                        for (i, slot) in armor_slots.iter().enumerate() {
                            if slot.favorited {
                                loaded_share_flags |= 1u32 << i;
                            }
                        }
                        for (j, slot) in dye_slots.iter().enumerate() {
                            if slot.favorited {
                                loaded_share_flags |= 1u32 << (crate::inv::ARMOR + j);
                            }
                        }
                    }
                    // The `.trplayer` inventory is the port's session MIRROR
                    // of `Player.inventory`; vanilla keeps the items on the
                    // character file, so a played `.plr` is authoritative
                    // (`Player.cs:56067-56090` — the 58-slot load already ran
                    // above). Only a file-less session (a debug/fake card)
                    // restores the world-side mirror.
                    if loaded_character.is_none() {
                        // A09-0377 (`Player.cs:55549-55552`): the v14 rows carry
                        // `type stack prefix favorited`; a v1-v13 sidecar loads
                        // prefix 0 / unfavorited (persist.rs).
                        for (i, slot) in saved.inventory_slots.iter().enumerate().take(INV) {
                            inventory[i] = ItemSlot {
                                kind: slot.kind,
                                name: registry::name(slot.kind),
                                count: slot.count,
                                prefix: slot.prefix,
                            };
                            if slot.favorited {
                                loaded_favorite_slots.push(i);
                            }
                        }
                    }
                    // W4-f44 SEAL — the played character's `.plr` owns the
                    // whole character state (research/132 §2c: "the `.plr`
                    // owns the permanent max; the sidecar wins on hp" is
                    // superseded — `Player.Deserialize` restores statLife from
                    // the `.plr`, `Player.cs:55943-55950`, and the C# has no
                    // sidecar). Re-apply the file's state so the stale sidecar
                    // values cannot overwrite it; the sidecar still supplies
                    // only the fields absent from the `.plr` (position/session
                    // bits). The inventory/look halves are the `.plr`'s (the
                    // hydration above), so the sidecar's session mirror no
                    // longer replaces them.
                    if let Some(file) = loaded_character.as_ref() {
                        p.hydrate_from_file(file);
                        apply_file_loadouts(p, file);
                        apply_file_banks(p, file);
                    }
                }
                // `NPCKillsTracker.Load` — the bestiary kill pairs ride the
                // sidecar's v5 line; they feed the tracker the App literal
                // below builds from.
                loaded_kills = saved.kills;
            }
        }
        // W4-g56 - the void-vault favorites restore from the character
        // sidecar (the `.plr` bank4-favourited rows are f44's lane; the
        // contract is in ANALYSIS). A fresh world (no sidecar) keeps the
        // all-false default. a15-persist01-2 - keyed on the active `.plr`
        // like the player state, never the shared world file. c3644: the
        // sidecar is format-independent, so the `.wld` path restores it too.
        let vault_favs = match play_player.as_deref() {
            Some(plr) => persist::load_vault_favorites_for_player(&world_path, plr),
            None => persist::load_vault_favorites(&world_path),
        };
        if let Some(favs) = vault_favs {
            if let Some(p) = player.as_mut() {
                p.vault_favorites = favs;
            }
        }
        if let Some(n) = crate::env::coins() {
            coins = n;
        }
        // `TR_DASH=<1|2|3|6>` pins `Player.dashType` through the `pinned_dash`
        // stand-in (the accessory granters - Tabi/EoC Shield/Master Ninja
        // Gear - arm it for real now; the pin survives the per-tick clear).
        if let Some(d) = crate::env::dash_type() {
            if let Some(p) = player.as_mut() {
                p.pinned_dash = d.clamp(0, 6);
            }
        }
        // `TR_MOUNT=<id|name>` pins a mount (the granting saddle items are
        // real items now — this stands in for the `miscEquips[3]` slot and
        // for tests/screenshots).
        if let Some(id) = crate::env::mount_pin() {
            if let Some(p) = player.as_mut() {
                p.pinned_mount = Some(id);
            }
        }
        // `TR_POSE=sit|sleep` pins the furniture pose for screenshots/tests:
        // the furniture tiles are written beside the spawn and the player is
        // snapped on through the real decode — the sim's own re-validation
        // then holds the pose (no input reaches the headless capture). The
        // tile writes run without a player too (`TR_NOPLAYER` + `TR_POSE`
        // verifies the furniture draw itself).
        if let Some(v) = crate::env::pose_mode() {
            apply_pose_pin(&mut world, player.as_mut(), v.trim());
        }
        // `TR_JUMPS=cloud,sandstorm,...` arms the extra-jump options — the
        // granting accessories (CloudinaBottle 53, SandstorminaBottle 857,
        // BlizzardinaBottle 987, FartinaJar 1724, TsunamiInABottle 3201) and
        // the mounts land with M3-EQUIP-3 / M2-MOUNT-1. `balloon` also lifts
        // the jump statics (`jumpBoost`, `Player.cs:19589-19593`).
        if let Some(list) = crate::env::jumps_list() {
            if let Some(p) = player.as_mut() {
                for name in list.split(',') {
                    if name.trim().eq_ignore_ascii_case("balloon") {
                        p.pinned_balloon = true;
                        p.jump_boost = true;
                        continue;
                    }
                    if let Some(j) = crate::player::ExtraJump::parse_name(name) {
                        p.pinned_jumps[j.index()] = true;
                        p.has_jump_options[j.index()] = true;
                        p.can_jump_again[j.index()] = true;
                    }
                }
            }
        }
        // `TR_WINGS=<ArmorIDs.Wing>` / `TR_BOOTS=<1..5>` pin the flight gear —
        // the granting accessories land with M3-EQUIP-3. The wings set
        // `hasWings` (the fall-damage suppressor, `Player.cs:15602`).
        if let Some(w) = crate::env::wings() {
            if let Some(p) = player.as_mut() {
                p.wings_logic = w.clamp(0, 51);
                let (fly, _, _, _, _, _) = crate::player::Player::wing_stats(w);
                p.wing_time_max = fly;
                p.has_wings = w > 0;
            }
        }
        if let Some(b) = crate::env::rocket_boots() {
            if let Some(p) = player.as_mut() {
                p.pinned_rocket_boots = b.clamp(0, 5);
                p.rocket_boots = b.clamp(0, 5);
            }
        }
        // The town roster's load (`WorldFile.cs:2884-2954`): a `.trwld`'s v10
        // records restore the block-B town list — the kind, the given name,
        // the position, the homelessness and the home tile. A world whose save
        // carries none (a freshly generated world, or a pre-v10 save) keeps
        // the vanilla-gen arrival: one homeless Guide at the spawn point,
        // which the look-for-home tick re-houses within seconds. A `.wld`'s
        // roster replaces these spawns outright below (`Main.npc[num2++]`).
        if sections.from_wld {
            // The file's roster wins; the Guide spawn is skipped (below).
        } else if sections.native.npcs.is_empty()
            && sections.native.towers.is_empty()
            && (!sections.loaded || sections.native_version < 10)
        {
            // c2299/c2300/c2301 — the starter ledger / Guide fallback is for
            // fresh generations and pre-v10 `.trwld` saves (no NPC section);
            // a loaded v10+ `.trwld` with an empty roster stays empty, as
            // `LoadNPCs` (`WorldFile.cs:2928-2976`) materialises only the
            // stored records.
            // W4-d105 lane 5 (#37): the gen-time starter-NPC ledger — the
            // `Guide` pass (`WorldGen.cs:19685-19897`) spawned these with
            // `NPC.NewNPC` at generation. A classic world carries exactly
            // one homeless Guide; the seed worlds carry their own rosters.
            // The records store the VANILLA netID; the name roll resolves
            // through the kind's `getNewNPCName` category
            // (`NPC.cs:7281-7325`).
            for rec in &world.gen_npcs {
                let Some((kind, _)) = crate::npc::kind_from_net_id(rec.kind as i32) else {
                    continue;
                };
                // `NPC.NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:80770`) — the
                // ledger carries the bottom-centre anchor; the port's Npc
                // x/y is the top-left position (`position.X -= width / 2`
                // with the integer half-width, `NPC.cs:17849`). Placement is
                // unconditional, like `NPC.NewNPC` — no collision probe.
                let (w, h) = kind.size();
                let mut npc = Npc::new(
                    kind,
                    rec.x - (w as i32 / 2) as f32,
                    rec.y - h,
                    1,
                    0.0,
                );
                // The port folds `NPC.direction` into `facing`
                // (`npc.rs:1803-1806`).
                npc.facing = rec.direction;
                // W5-NPC-ACTIVE (review deep_ws_npcs #5) — `WorldGen.
                // SpawnStarterNPCs` sets `homeless = true` on every starter
                // record (`WorldGen.cs:19712/19736/.../19895`) while also
                // writing homeTileX/Y. The port models homeless as
                // `home == None`, so the starter spawns materialise
                // homeless; the look-for-home tick re-homes them
                // (`npcs.rs`'s 2 s scan). The ledger's home_x/y stays the
                // C# fallback but is not a housed anchor. The ledger's
                // `homeless` bit decides the housed spawn: only the default
                // dungeon's Old Man (`DungeonUtils.cs:1676-1679`,
                // `homeless = false`) is housed; the error-world / frozen
                // rewrites' Old Man/Santa stay homeless (A08-0171).
                if !rec.homeless {
                    npc.home = Some((rec.home_x, rec.home_y));
                    npc.homeless = false;
                } else {
                    npc.home = None;
                    // A03-0022 / `WorldGen.cs:19871-19874`: the starter's raw
                    // `homeTileX/homeTileY` stays on `home_anchor` so the
                    // to_wld/saveglue/msg-60 readers persist the C# tiles.
                    npc.home_anchor = if rec.home_x == -1 && rec.home_y == -1 {
                        None
                    } else {
                        Some((rec.home_x, rec.home_y))
                    };
                    npc.homeless = true;
                }
                npc.given_name = if !rec.given_name_key.is_empty() {
                    crate::lang::text(rec.given_name_key)
                } else {
                    starter_npc_name(rec.kind, rec.name_roll, rec.name_variation)
                };
                // `NPC.cs:19977`/`:19992` — the starter arms that pin
                // `townNpcVariationIndex = 1` (the anniversary Angora bunny 656,
                // the infected Dryad) must materialise with that variant. A
                // negative ledger value means "untouched" (the rolled 0).
                if rec.variation >= 0 {
                    npc.variation_index = rec.variation;
                }
                npcs.push(npc);
            }
            // Pre-ledger saves (and a ledger whose spawns all collided)
            // keep the vanilla-gen arrival: one homeless Guide at the spawn
            // point, which the look-for-home tick re-houses within seconds.
            // Town-aware emptiness, not raw vec emptiness: a roster of
            // non-town starters (if the ledger ever carries one) must not
            // suppress the starter Guide (`WorldGen.cs:19685-19897`).
            if !npcs
                .iter()
                .any(|n| n.kind.is_town_resident() || n.kind.is_town_pet())
            {
                // `NPC.NewNPC` places the starter Guide unconditionally at the
                // spawn column's surface (`WorldGen.cs:20053`) — no collision
                // probe, so the fallback cannot drop the Guide.
                let (gw, gh) = NpcKind::Guide.size();
                let gtop = world.surface_of(world.spawn_x);
                let mut guide = Npc::new(
                    NpcKind::Guide,
                    world.spawn_x as f32 * TILE_PX + 8.0 - (gw as i32 / 2) as f32,
                    gtop as f32 * TILE_PX - gh,
                    1,
                    0.0,
                );
                // `NPC.NewNPC` → `GiveTownUniqueDataToNPCsThatNeedIt`
                // (`NPC.cs:81748`/`:81818-81835`): the starter Guide names
                // himself at spawn — two `genRand` draws through the legacy
                // profile (`npc_names.rs`). The C# `Main.rand` is the
                // worldgen stream here; the legacy profile rolls variation
                // 0 and never draws it, so the seed stand-in is inert.
                let shimmered = crate::town::ShimmeredTownNpcs::from_wld_indices(if sections.from_wld {
                    &sections.data.npcs.shimmered
                } else {
                    &sections.native.shimmered
                })
                .is_shimmered(NpcKind::Guide.net_id());
                let mut main_rand = tr_core::unified_random::UnifiedRandom::new(world.seed as i32);
                crate::npc_names::give_town_unique_data(
                    &mut guide,
                    &mut main_rand,
                    &mut world.frame_rng,
                    shimmered,
                );
                npcs.push(guide);
            }
        } else {
            for rec in &sections.native.npcs {
                // An unknown kind is skipped, ' ownership read.
                let Some(kind) = NpcKind::from_u16(rec.kind) else {
                    continue;
                };
                // `LoadNPCs` (`WorldFile.cs:2932-2956`) places the saved
                // record straight into its slot at the stored position — no
                // surface/collision probe (`Npc::new` ≈ `SetDefaults`).
                let mut npc = Npc::new(kind, rec.x, rec.y, 1, 0.0);
                // A03-0022 / `LoadNPCs:2944-2946`: `homeless` and the raw
                // `homeTileX/homeTileY` pair are independent fields (a
                // homeless record keeps its stale tiles, `SaveNPCs:1750-1752`
                // writes the pair raw), so keep the pair unless it is the
                // `(-1, -1)` `SetDefaults` sentinel — the same fold as
                // `npc::from_wld` (c8734-c8736).
                npc.home = if rec.home_x == -1 && rec.home_y == -1 {
                    None
                } else {
                    Some((rec.home_x, rec.home_y))
                };
                npc.homeless = rec.homeless;
                // A09-0156: v29 persists the stable uid; a pre-v29 record
                // reads 0 and takes the next free uid in the restore below.
                npc.uid = rec.uid;
                npc.given_name = rec.given_name.clone();
                // W4-f43b: the v18 per-record variation byte restores the
                // rolled variant (a pre-v18 record loads 0).
                npc.variation_index = rec.variation_index;
                // c2308: the v27 `homelessDespawn` flag (`WorldFile.cs:2951-2954`).
                npc.homeless_despawn = rec.homeless_despawn;
                npcs.push(npc);
            }
            // v28: `SaveNPCs` block C (`WorldFile.cs:1763-1774`) — the
            // `SavesAndLoads` passives restore as live NPCs, the same tower arm
            // `npc::from_wld` materialises for the `.wld` roster.
            for tower in &sections.native.towers {
                let Some(kind) = NpcKind::from_u16(tower.kind) else {
                    continue;
                };
                npcs.push(Npc::new(kind, tower.x, tower.y, 1, 0.0));
            }
        }
        // `LoadNPCs` (`LoadWorld_Version2:1791`): a `.wld`'s town list IS the
        // world's NPCs, so the file replaces the startup spawns outright
        // (`Main.npc[num2++] = ...`, the C# shape — the spawn loop runs during
        // play, not at load). The town rooms ride along because
        // `FixAgainstExploits`' home re-validation consults them.
        if sections.from_wld {
            npcs = crate::npc::from_wld(&sections.data.npcs);
            // `LoadNPCs` (`WorldFile.cs:2977-2987`): pre-251 saves carry no
            // persisted `unlocked*Spawn` flags, so the loader derives them from
            // the town list it just materialised (`NPC.AnyNPCs(id)`).
            if sections.version < 251 {
                let has = |id: i32| npcs.iter().any(|n| n.kind.net_id() == id);
                world.unlocked_merchant_spawn = has(17);
                world.unlocked_demolitionist_spawn = has(38);
                world.unlocked_party_girl = has(208);
                world.unlocked_dye_trader_spawn = has(207);
                world.unlocked_truffle_spawn = has(160);
                world.unlocked_arms_dealer_spawn = has(19);
                world.unlocked_nurse_spawn = has(18);
                world.unlocked_princess = has(663);
            }
        }
        // `LoadWorld_LastMinuteFixes` → `FixAgainstExploits:1861`: the home
        // re-validation runs after every section is read (the town rooms
        // among them), not during `LoadNPCs` — for the `.wld` roster and the
        // native `.trwld` restore alike.
        crate::town::fix_town_npc_homes(&world, &mut npcs, &mut town_rooms);
        // Debug spawn override: place the player at a tile coordinate (the camera follows).
        if let Some((tx, ty)) = crate::env::spawn_xy() {
            if let Some(p) = player.as_mut() {
                p.teleport(
                    tx as f32 * TILE_PX + 8.0 - player::WIDTH * 0.5,
                    ty as f32 * TILE_PX,
                );
            }
        }
        if crate::env::boss_set() {
            if let Some(p) = &player {
                // `TR_BOSS=golem` places the Golem body for the family's
                // deterministic shots (the parts ride the body's one-shot
                // init); `TR_BOSS=deerclops` places the Deerclops beside
                // the player on the ground; any other value (or a bare
                // flag) keeps the King Slime. The Golem body takes the
                // `SetDefaults` alpha fade.
                let boss = crate::env::boss_mode();
                if boss == "golem" {
                    let (bw, bh) = NpcKind::Golem.size();
                    let mut g = Npc::new(
                        NpcKind::Golem,
                        p.x + 12.0 * TILE_PX,
                        p.y + p.height - bh,
                        1,
                        0.0,
                    );
                    g.hp = g.max_hp;
                    // R22 G3: the ctor carries `SetDefaults`' alpha = 255
                    // (`NPC.cs:12175`) — the fade rides the machine's
                    // `alpha -= 10` (`:19535-19543`).
                    npcs.push(g);
                } else if let Some(state) = boss.strip_prefix("deerclops") {
                    // The Deerclops' box is 60x154 (`SetDefaults` 668,
                    // `NPC.cs:17451-17452`) — the shot hook stands it on
                    // the ground beside the player; the optional
                    // `deerclops,<ai0>` suffix pins an attack state so the
                    // spells' sequences are capturable (the fight's
                    // walk sends the boss off the terrain otherwise).
                    let (bw, bh) = NpcKind::Deerclops.size();
                    let mut d = Npc::new(
                        NpcKind::Deerclops,
                        p.x + 8.0 * TILE_PX,
                        p.y + p.height - bh,
                        1,
                        0.0,
                    );
                    d.hp = d.max_hp;
                    if let Ok(s) = state.trim_start_matches(',').parse::<i32>() {
                        d.ai[0] = s as f32;
                        d.ai[1] = 12.0;
                    }
                    npcs.push(d);
                } else if boss == "prime" {
                    // Skeletron Prime (`TR_BOSS=prime`, M4-NPC-3j): the head
                    // above the player; its machine's one-shot
                    // `wants_limbs` init spawns the four limbs on the next
                    // tick, so the shot hook captures the whole boss.
                    let mut b = Npc::new(
                        NpcKind::SkeletronPrime,
                        p.x + 12.0 * TILE_PX,
                        p.y - 14.0 * TILE_PX,
                        1,
                        0.0,
                    );
                    b.hp = b.max_hp;
                    npcs.push(b);
                } else if let Some(n) = Npc::spawn_king_slime(&world, (p.x / TILE_PX) as i32 + 12) {
                    npcs.push(n);
                }
            }
        }
        if let Some(v) = crate::env::slime_at() {
            for x in v.split(',').filter_map(|s| s.trim().parse::<i32>().ok()) {
                if let Some(n) = Npc::spawn_slime(&world, x) {
                    npcs.push(n);
                }
            }
        }
        // `TR_NPC=<kind>[,<kind>…]`: the humanoid-walker verification hook —
        // the kinds stand beside the player so the draw's rows ride each
        // sheet's `Main.npcFrameCount` (the town 21-26, the goblins 16/21,
        // the cave walkers 15, the zombie's single frame).
        if let Some(v) = crate::env::npc_names() {
            if let Some(p) = &player {
                // The lineup spreads one kind every three tiles to the right
                // so a single screenshot shows each sprite on its own — the
                // v1 piled every kind on the same spot and the audit could
                // only see a jumble.
                for (slot, name) in v.split(',').map(|s| s.trim()).enumerate() {
                    let kind = match name {
                        "guide" => NpcKind::Guide,
                        // The Eye of Cthulhu's six-row strip (BUG-22's
                        // shadowed arm) and the Travelling Merchant's shared
                        // walk band.
                        "eoc" => NpcKind::EyeOfCthulhu,
                        "travellingmerchant" => NpcKind::TravellingMerchant,
                        "zombie" => NpcKind::Zombie,
                        "skeleton" => NpcKind::Skeleton,
                        "peon" => NpcKind::GoblinPeon,
                        "thief" => NpcKind::GoblinThief,
                        "warrior" => NpcKind::GoblinWarrior,
                        "archer" => NpcKind::GoblinArcher,
                        "tinkerer" => NpcKind::GoblinTinkerer,
                        "merchant" => NpcKind::Merchant,
                        "goldfish" => NpcKind::Goldfish,
                        "piranha" => NpcKind::Piranha,
                        "shark" => NpcKind::Shark,
                        "cavebat" => NpcKind::CaveBat,
                        "junglebat" => NpcKind::JungleBat,
                        "hellbat" => NpcKind::Hellbat,
                        "voodoodemon" => NpcKind::VoodooDemon,
                        "sorcerer" => NpcKind::GoblinSorcerer,
                        "tim" => NpcKind::Tim,
                        "darkcaster" => NpcKind::DarkCaster,
                        "fireimp" => NpcKind::FireImp,
                        // The martians' lineup (M4-NPC-3i): the ground
                        // group's per-kind sheets, the probe/drone, the
                        // Scutlix pair and the saucer family's four strips.
                        "officer" => NpcKind::MartianOfficer,
                        "grunt" => NpcKind::GrayGrunt,
                        "engineer" => NpcKind::MartianEngineer,
                        "zapper" => NpcKind::GigaZapper,
                        "scrambler" => NpcKind::BrainScrambler,
                        "raygunner" => NpcKind::RayGunner,
                        "walker" => NpcKind::MartianWalker,
                        "probe" => NpcKind::MartianProbe,
                        "drone" => NpcKind::MartianDrone,
                        "rider" => NpcKind::ScutlixRider,
                        "scutlix" => NpcKind::Scutlix,
                        "saucer" => NpcKind::MartianSaucer,
                        "turret" => NpcKind::MartianSaucerTurret,
                        "cannon" => NpcKind::MartianSaucerCannon,
                        "saucercore" => NpcKind::MartianSaucerCore,
                        // The Prime family (M4-NPC-3j): the head plus its
                        // four limbs (the martian "cannon" already holds
                        // the saucer mount, so the Prime's takes the
                        // `primecannon` spelling).
                        "prime" => NpcKind::SkeletronPrime,
                        "primecannon" => NpcKind::PrimeCannon,
                        "primesaw" => NpcKind::PrimeSaw,
                        "primevice" => NpcKind::PrimeVice,
                        "primelaser" => NpcKind::PrimeLaser,
                        // The Twins (M4-NPC-3k): the two eyes ride their
                        // hover machines up beside the player once spawned.
                        "retinazer" => NpcKind::Retinazer,
                        "spazmatism" => NpcKind::Spazmatism,
                        // The Lunar pillars (M4-NPC-3l): the four towers
                        // spawn on the ground beneath the player (their
                        // machines hover them up over the first ticks).
                        "stardust" => NpcKind::StardustTower,
                        "nebula" => NpcKind::NebulaTower,
                        "solar" => NpcKind::SolarTower,
                        "vortex" => NpcKind::VortexTower,
                        "cultist" => NpcKind::AncientCultist,
                        // The pillar families' own-sheet audit (M4-NPC-3t):
                        // each kind must draw its OWN `NPC_<netID>` strip, so
                        // the lineup shows eight different sprites.
                        "stardustcell" => NpcKind::StardustCellBig,
                        "stardustspider" => NpcKind::StardustSpiderBig,
                        "stardustsoldier" => NpcKind::StardustSoldier,
                        "solarselenian" => NpcKind::SolarSelenian,
                        "solarcrawltipede" => NpcKind::SolarCrawltipedeHead,
                        "nebulafloater" => NpcKind::NebulaFloater,
                        "predictor" => NpcKind::Predictor,
                        "vortexhunter" => NpcKind::VortexHunter,
                        "vortexalien" => NpcKind::VortexAlien,
                        "vortexheadcrab" => NpcKind::VortexHeadcrab,
                        "moonlordhead" => NpcKind::MoonLordHead,
                        // The Moon Lord's parts (M4-NPC-3v): the hands draw
                        // from their own `(120, 180)` origin, the core carries
                        // its torso halves and the free eye from `(40, 40)`.
                        "moonlordhand" => NpcKind::MoonLordHand,
                        "moonlordcore" => NpcKind::MoonLordCore,
                        "moonlordfreeeye" => NpcKind::MoonLordFreeEye,
                        "dd2darkmage" => NpcKind::DD2DarkMage,
                        "dd2bartender" => NpcKind::DD2Bartender,
                        // The Plantera + the Brain (M4-NPC-3o): the shared
                        // case-262/266 machine.
                        "plantera" => NpcKind::Plantera,
                        "brain" => NpcKind::BrainOfCthulhu,
                        "creeper" => NpcKind::Creeper,
                        // The Queen Bee (M4-NPC-3p).
                        "queenbee" => NpcKind::QueenBee,
                        "kingslime" => NpcKind::KingSlime,
                        // fix15 H35 — the Empress fixture (the wings/halo
                        // need the phase-2 latch and a materialised alpha).
                        "empress" => NpcKind::EmpressOfLight,
                        // fix15 H36 — the pirate family's own sheets (the
                        // v1 drew the Deckhand art for all four).
                        "pirate" => NpcKind::PirateDeckhand,
                        "piratemate" => NpcKind::PirateCaptainsMate,
                        "piratearcher" => NpcKind::PirateArcher,
                        "piratecorsair" => NpcKind::PirateCorsair,
                        "piratecaptain" => NpcKind::PirateCaptain,
                        // The boss parts (M4-NPC-3r).
                        "wof" => NpcKind::WallOfFlesh,
                        "wofeye" => NpcKind::WallOfFleshEye,
                        "hungry" => NpcKind::Hungry,
                        "skeletronhead" => NpcKind::SkeletronHead,
                        // S1-D-3 W-9 fishron wiring — the boss + hazards.
                        "fishron" => NpcKind::DukeFishron,
                        "bubble" => NpcKind::DetonatingBubble,
                        "sharkron" => NpcKind::Sharkron,
                        "sharkron2" => NpcKind::Sharkron2,
                        _ => continue,
                    };
                    let (kw, kh) = kind.size();
                    let mut n = Npc::new(
                        kind,
                        p.x + (4 + 3 * slot) as f32 * TILE_PX,
                        p.y + p.height - kh,
                        1,
                        0.0,
                    );
                    // The Moon Lord's parts declare `lifeMax = 0` (they die
                    // with the core, `NPC.cs`), so the spawn would be an
                    // instant corpse on the shot frame — give the lineup a
                    // survivable pool.
                    n.hp = n.max_hp.max(1000);
                    // fix15 H35 — the Empress shot: materialised (alpha 0,
                    // `Opacity` 1) in phase 2 (`ai[3] = 1`, the Extra_187
                    // wings + halo) at the pattern state.
                    if n.kind == NpcKind::EmpressOfLight {
                        n.alpha = 0;
                        n.ai[0] = 1.0;
                        n.ai[1] = 30.0;
                        n.ai[3] = 1.0;
                        n.target = 0;
                    }
                    // The saucer family's `FindFrame` cases read the core's
                    // mirrored `ai[3]` clock; give the spawn a mid-band value
                    // so the lineup shows the attack rows rather than the
                    // stripped idle frame.
                    if n.kind.is_martian() {
                        n.ai[3] = 100.0;
                    }
                    // The Moon Lord's hands split by their `ai[2]` slot (0 =
                    // right, 1 = left, `AI_078`) and the core self-kills
                    // without both hands plus the head (`:41251-41291`) —
                    // alternate the slot so a lineup of two hands keeps the
                    // core alive and shows both mirrors.
                    if n.kind == NpcKind::MoonLordHand {
                        n.ai[2] = (slot % 2) as f32;
                    }
                    npcs.push(n);
                }
            }
        }
        let dev_break = crate::env::dev_break_xy();
        // `TR_PLACE=x,y,kind[;x,y,kind…]`: place tiles on the first update, in order.
        let dev_place: Vec<(i32, i32, u16)> = crate::env::dev_place_list();
        // `TR_SPOUT=x,y`: build the `FindWaterfalls` half-brick case at a fixed tile (a half
        // brick with full liquid on its right and a clear drop below) so the waterfall
        // overlay can be screenshotted deterministically.
        if let Some((x, y)) = crate::env::spout_xy() {
            // W4-g83: the dev carve's framing dispatch rides a fresh
            // world-seed stream (the load-time genRand stand-in — no player
            // tick exists yet; the cascade draws nothing on a plain carve).
            let mut dev_rng = tr_core::UnifiedRandom::new(world.seed as i32);
            for j in 1..=14 {
                edit::kill_tile(&mut world, x, y + j, true, &mut dev_rng);
            }
            edit::kill_tile(&mut world, x, y, true, &mut dev_rng);
            if edit::place_tile(&mut world, x, y, 1) {
                if let Some(t) = world.tile_mut(x, y) {
                    t.flags |= tr_core::tile::FLAG_HALF_BRICK;
                }
            }
            for (dx, dy) in [(1, 0), (1, -1)] {
                if let Some(t) = world.tile_mut(x + dx, y + dy) {
                    t.liquid = 255;
                    // `TR_SPOUT_KIND=<0..3>`: the fall's liquid kind (1 = lava) so
                    // the typed waterfall branches and their `AddLight` glow are
                    // screenshotable.
                    let kind_flag = crate::env::spout_kind();
                    t.flags |= kind_flag;
                }
            }
        }
        // `TR_CHEST`: the chest-panel screenshot fixture — a style-0 chest on
        // the spawn plateau's floor, stocked and opened (`OpenChest`'s state
        // arms: `chest`/`chestX`/`chestY` :33507-33522, `playerInventory` and
        // the crafting close ride the same path, `chest.rs:406-412`).
        let mut tr_chest_store: Vec<craft::WorldChest> = Vec::new();
        let tr_chest = if crate::env::chest_fixture() {
            let cx = world.spawn_x + 3;
            // The first solid tile below the spawn point; the 2×2 sits on it.
            let mut gy = world.spawn_y;
            while gy < world.height && !world.is_active(cx, gy) && !world.is_active(cx + 1, gy) {
                gy += 1;
            }
            let cy = gy - 2;
            // The 2×2 chest tile: the style-0 frame corners 0/18 (the 18 px
            // sheet pitch — `chest.rs`'s test fixture shape, `Chest.cs`'s
            // frame layout).
            for (dx, dy) in [(0i32, 0i32), (1, 0), (0, 1), (1, 1)] {
                if let Some(t) = world.tile_mut(cx + dx, cy + dy) {
                    t.kind = 21;
                    t.frame_x = if dx == 1 { 18 } else { 0 };
                    t.frame_y = if dy == 1 { 18 } else { 0 };
                    t.flags |= tr_core::tile::FLAG_ACTIVE;
                }
            }
            let idx = crate::chest::create_chest(&mut tr_chest_store, cx, cy);
            // A few stocked slots so the screenshot shows the item-icon path
            // (`draw_slot`'s existing item draw — verified, not reinvented).
            // The store's `ItemSlot`s since the M3-CHEST-INT upgrade — the
            // same kinds/counts, so the screenshot pixels are unchanged.
            tr_chest_store[idx].slots.extend_from_slice(&[
                crate::item::ItemSlot {
                    kind: 9,
                    name: crate::registry::name(9),
                    count: 6,
                    prefix: 0,
                },
                crate::item::ItemSlot {
                    kind: 166,
                    name: crate::registry::name(166),
                    count: 42,
                    prefix: 0,
                },
                crate::item::ItemSlot {
                    kind: 71,
                    name: crate::registry::name(71),
                    count: 3,
                    prefix: 0,
                },
            ]);
            Some((idx as i32, cx, cy))
        } else {
            None
        };
        // The open state lives on the player (`Player.chest`, the C#
        // location — M3-CHEST-INT's unify): the fixture stages it on the
        // spawned player. `TR_CHEST` + `TR_NOPLAYER` stages no open panel
        // (no player = no container state, C#-faithful); the fixture's
        // screenshot combos keep the player.
        if let (Some(p), Some((idx, cx, cy))) = (player.as_mut(), tr_chest) {
            p.chest = idx;
            p.chest_x = cx;
            p.chest_y = cy;
        }
        let world_seed = world.seed;
        let mut wind = tr_core::wind::Wind::new(world_seed as u32);
        wind.world_surface = world.world_surface;
        wind.sway_enabled = !crate::env::no_wind();
        // M5-SEED-1: `Wind.remix_world` is the wind module's stand-in for
        // `Main.remixWorld` (`WorldGen.cs:11221`) — the rain/wind gates read
        // it (`rain.rs:524-592`, `wind.rs:294-329`). The world's own flag set
        // is the source, so a remix world's rain starts like vanilla.
        wind.remix_world = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
        let mut liquids_sim = LiquidSystem::new(&world);
        // `Main.Setting_UseReducedMaxLiquids` (`slowliquids=1`, applied to
        // the settings in `main.rs`): the flag rides the liquid system so
        // `ReInit`'s 5000 cap (`Liquid.cs:98-101`), the pass-head quickFall
        // OR-arm (`:1057-1060`) and the gfx budgets (`Main.cs:17080-17083`/
        // `:17108-17111`) all read it. False (stock) changes nothing.
        liquids_sim.set_reduced_max_liquids(settings.reduced_max_liquids);
        let mut rain = Rain::new(world_seed);
        // `SetOngoingToTemps` (`WorldFile.cs:159-162`): the load applies the
        // save-time snapshot — the rain event comes back, `cloudAlpha` :=
        // `maxRaining`. The triple rode the `.trwld` v14 block (S1-J-7).
        rain.restore_saved(world.raining, world.rain_time, world.max_raining);
        // `SecretSeed.DoRainsForAYear` (`WorldGen.cs:1865-1881`): the
        // moreLightning arm pins `Main.cloudAlpha = 0.9f` after
        // `ChangeRain(instant: true, 1f)` gave `maxRaining` 1.0. A fresh
        // `rainsForAYear` world carries that on `World.cloud_alpha`; loaded /
        // ordinary worlds carry 0 and keep the `SetOngoingToTemps` rule
        // (`cloudAlpha := maxRaining` applied by `restore_saved` above).
        if world.cloud_alpha > 0.0 {
            rain.restore_cloud_alpha(world.cloud_alpha);
        }
        // a17-cld-01-3 — `WorldFile.cs:2169`: the SAVED `cloudBGActive` seeds
        // `Main.cloudBGAlpha` (1 for an active bank, else 0) before the first
        // draw's `cloud_bg_draw_step` ramp; the `:2170` re-roll then evolves it.
        if world_was_loaded {
            rain.seed_cloud_bg_from_saved(world.cloud_bg_active);
        }
        // `Main.cs:2383-2393` static initialisers: X/Y = -1, Strength = 0 — the
        // (strength, x, y) tuples start at the declaration values, not
        // (0, 0, 0) (a 0-position triple would pass the `x == -1 || y == -1`
        // 2D gate of `LegacySoundPlayer.cs:376` differently). These statics
        // have NO world-load reset.
        let ambient_waterfall = (0.0, -1.0, -1.0);
        let ambient_lavafall = (0.0, -1.0, -1.0);
        // The retro-only `oldDrawWater` scan (`Main.cs:59163`, called at
        // `:59130`) writes this triple on Retro/Trippy frames
        // (`tr_core::retro_water`, W4-g73 closeout); every other mode keeps the
        // last value (the declaration default until the first retro frame).
        let ambient_lava = (0.0, -1.0, -1.0);
        let ambient_counter = 0.0f32;
        // `Main.atmo` starts at its surface value; recomputed per draw below.
        let atmo = 1.0_f32;

        // Character name and the session menu (`M6`): screenshots and debug hooks skip
        // the menu so the deterministic output stays unchanged. A loaded
        // character's file name wins (`Main.ActivePlayerFileData.Player.name`);
        // without one the C# default is the empty name (`PendingPlayer.name = ""`,
        // `Main.cs:50466`), not an invented random name.
        let player_name = loaded_character
            .as_ref()
            .map(|f| f.name.clone())
            .or_else(crate::env::player_name)
            .unwrap_or_default();
        // A09-0076 — `-j`/`-join` (`LaunchInitializer.cs:43-46`, `Main.cs:5419-5427`):
        // the launch auto-join is a boot-only intent (a `swap_world` rebuild must not
        // re-arm it) and in the interactive flow it waits for the character pick
        // (`Main.SelectPlayer`'s autoJoin arm, `Main.cs:68067-68076`); the
        // skip-menu harness pins keep the immediate connect.
        let join_target = if swap_rebuild {
            None
        } else {
            crate::env::join_target()
                .map(|addr| (addr, crate::env::join_password().unwrap_or_default()))
        };
        // A09-0351 — `-j`/`-join` + a present `-pass`/`-password` sets
        // `Main.autoPass` (`LaunchInitializer.cs:43-52` → `AutoJoin` +
        // `AutoPass`), so an empty `-pass` still auto-answers `38`.
        let auto_pass = !swap_rebuild && crate::env::launch_auto_pass();
        let joined_before = crate::env::joined_before();
        let force_menu = crate::env::force_menu();
        // `TR_UI=<screen>` presets the front-end flow state after construction
        // (the `TR_PAGE` pattern; the plan Task 5 hook table).
        let tr_ui = crate::env::ui_preset_name();
        let skip_menu = (!force_menu && crate::env::shot_set())
            || crate::env::cam_set()
            || crate::env::hold_set()
            || crate::env::no_menu()
            || crate::env::map_open()
            || joined_before
            || tr_ui.is_some();
        // A09-0076 — an interactive launch auto-join opens the socket only in
        // `SelectPlayer` (`Main.cs:68067-68076`); the skip-menu harness pins keep
        // the old immediate connect so scripted joins don't wait on a card click.
        let defer_auto_join = join_target.is_some() && !skip_menu;
        let menu_state = if skip_menu {
            None
        } else {
            let mut m = menu::Menu::new(settings.clone(), player_name.clone());
            // A09-0076 — a launch auto-join connects in `SelectPlayer`, not here.
            m.connecting = false;
            // `if (_needsLanguageSelect) menuMode = 1212;` (`Main.cs:10941-10944`):
            // a config.json without a "Language" key boots into the first-run
            // language picker (a19-settings-load-9).
            if m.settings.needs_language_select {
                m.page = menu::Page::LanguageInitial;
            }
            Some(m)
        };
        let mut net_role = NetRole::Off;
        if skip_menu {
            if let Some((addr, pw)) = join_target.as_ref() {
                match net::Client::connect(addr) {
                    Ok(c) => {
                        log::info!("joining {addr}");
                        net_role = NetRole::Client(c);
                    }
                    Err(e) => log::warn!("connect to {addr} failed: {e:#}"),
                }
            }
        }
        let mut world_map = map::WorldMap::new(&world);
        if crate::env::map_open() {
            world_map.set_open(true);
        }
        // `WorldGen.cs:7150`: `new WorldSections(maxTilesX / 200,
        // maxTilesY / 150)` — the truncating grid, resident-armed. The
        // dims are captured before the struct literal moves `world`.
        let section_manager = crate::map_sections::MapSections::new(world.width, world.height);
        // `TR_AMBIENCE=<SkyEntityType>[,seed]`: queue one forced spawn (the
        // `AmbienceServer.ForceEntitySpawn` path, `AmbienceServer.cs:139-142`)
        // with a pinned seed, so the creature skies stay screenshotable
        // without waiting for the 10-120 s scheduler. Test harness only.
        let ambience_pin = crate::env::ambience_pin();
        // The chests' loot is fixed at GENERATION time (S1-A-4): the
        // placement sites rolled it through the stocking hook and the
        // records ride `World.chests`, so a freshly generated world's store
        // reads them directly — the C#'s `AddBuriedChest` inline shape. A
        // `.wld` load runs no worldgen, so its store is the file's own
        // chests (`LoadChests`, `WorldFile.cs:2723-2805` — `Main.chest` is
        // the file, nothing rolls); a `.trwld` load's store is the file's
        // native records (the gen-time loot the save carried). The
        // `TR_CHEST` fixture merges in as before.
        let ore_tiers_seed = world.ore_tiers;
        let seeded_chests = crate::chest_gen::store_from_records(&world, &sections.native.chests);
        // M6-SAVE-1c: `BannerSystem.Load` (`BannerSystem.cs:188-212`) — the
        // v8 section's recorded counts restore the tally; the vanilla rides
        // them inside the world-flags block. W4-f45: a `.wld` load reads the
        // dense kill array out of the flags block (`World.banner_kill_counts`)
        // and re-sparsifies it (the non-zero entries, ascending banner id).
        let seeded_banners: Vec<(i32, i32)> = seeded_banner_kills(&world, &sections);
        // W4-e24 / L1-10: `BannerSystem.Load`'s `version >= 289` claimable
        // half (`BannerSystem.cs:203-211`) — a `.wld` reads the dense array
        // the flags block handed the world (`World.banner_claimable`), a
        // `.trwld` the v18 side section; both re-sparsify here.
        let seeded_claimable: Vec<(i32, u16)> = seeded_banner_claimable(&world, &sections);
        let world_chests = if sections.from_wld {
            // A09-0251 — `WorldFile.cs:727`: files with version <= 87 take
            // `LoadWorld_Version1_Old_BeforeRelease88` (`:3890-3930`), which
            // reads the chest records raw — no `LoadChests` duplicate pass
            // (`:2815-2830`), no pre-115 `FixDresserChests` (`:2835-2838`) and
            // no `LoadWorld_LastMinuteFixes` → `FixAgainstExploits` (`:1877`),
            // all Version2-only. Only the Version2 path runs them.
            let loaded = if sections.version >= 88 {
                let mut loaded =
                    crate::chest::from_wld_with_rng(&sections.data.chests, rngs.global());
                // `LoadChests:2801-2804`: the pre-115 dresser pass runs after
                // the file's records are in the store (`FixDresserChests:3269`),
                // and only for a file old enough to predate the stored chest list.
                if sections.version < 115 {
                    crate::chest::fix_dresser_chests(&mut loaded, &world);
                }
                loaded
            } else {
                crate::chest::from_wld_v1_with_rng(&sections.data.chests, rngs.global())
            };
            // The `TR_CHEST` fixture merges over a `.wld`'s store too (its
            // 2x2 tiles were injected above).
            crate::chest_gen::merge_store(loaded, tr_chest_store)
        } else {
            // The `.trwld`/fresh-world path: the file's native records (the
            // gen-time loot for a saved generated world) + the `TR_CHEST`
            // fixture. Nothing rolls (S1-A-4).
            crate::chest_gen::merge_store(seeded_chests, tr_chest_store)
        };
        // `merge_store` appends the fixture after the file records, so the
        // player's open-chest handle is re-pointed at the fixture's
        // post-merge index.
        if let (Some((_, cx, cy)), Some(p)) = (tr_chest, player.as_mut()) {
            if let Some(pos) = world_chests.iter().position(|c| c.tile == (cx, cy)) {
                p.chest = pos as i32;
            }
        }
        // `WorldFile.cs:777` — `Main.weatherCounter = WorldGen.genRand.Next(3600,
        // 18000)`: `genRand` is the bare `Main.rand` (`WorldGen.cs:4349`) and
        // `LoadWorld` runs outside every `SwapRandom`, so the load-tail draw is
        // on `rngs.global()` (A09-0072), after `LoadChests`' prefix re-rolls and
        // before `NPC.setFireFlyChance()` (`:781`) / `AmbienceServer`'s
        // `Next(600, 7200)`. Without it frame 1 runs the cloud jump.
        cloud_field.arm_weather_counter(rngs.global());
        // `LoadBestiary:3402` + `LoadCreativePowers:3418` (the last two
        // sections, applied to their state owners). A `.wld`'s bestiary tracker
        // *replaces* the built one — the world file is the `.wld` write target
        // for the kills (owner decision 2026-11-08) and the sights/chats have
        // no other form, so an empty bag would wipe them. The `.trwld` half:
        // M6-SAVE-1d's native v9 section is the vanilla home
        // (`NPCKillsTracker.Save`); a pre-v9 world falls back to the
        // `.trplayer` sidecar's line, which stays the back-compat restore.
        let mut app_bestiary = {
            let mut tracker = tr_core::bestiary::WorldBestiary::new();
            if sections.from_wld {
                tracker = tr_core::wld::sections::bestiary::from_wld(&sections.data.bestiary);
            } else {
                let world_kills: Vec<(String, i32)> = sections
                    .native
                    .bestiary
                    .iter()
                    .map(|b| (b.credit_id.clone(), b.kills))
                    .collect();
                // A pre-v9 `.trwld` (or a fresh world, native_version 0) has no
                // native v9 bestiary section: only then fall back to the
                // `.trplayer` sidecar. A v9+ file's section is authoritative
                // even when empty (C# `LoadBestiary` reads only the world).
                let kills = if sections.native_version < 9 {
                    loaded_kills
                } else {
                    world_kills
                };
                tracker.kills.load_pairs(kills.into_iter());
                // v28: `SaveBestiary` (`WorldFile.cs:3458-3462`) — the
                // `NPCWasNearPlayerTracker`/`NPCWasChatWithTracker` credit-id
                // sets; a pre-v28 file carries none.
                tracker.load_sights(sections.native.bestiary_sights.iter().cloned());
                tracker.load_chats(sections.native.bestiary_chats.iter().cloned());
            }
            // `NPC.cavernMonsterType` (`NPC.cs:6599`): the provider clamp reads
            // the world's 2x3 grid; mirror it before any completion check.
            tracker.cavern_monster_type = world.cavern_monster_type;
            tracker
        };
        let mut creative_powers = crate::creative::CreativePowers::new();
        if sections.from_wld {
            crate::creative::apply_persistent(&mut creative_powers, &sections.data.creative_powers);
        } else {
            // L1-6: the `.trwld` v20 side carries the same per-world records
            // (the port's own section — the C# only has the `.wld` shape).
            crate::creative::apply_persistent(&mut creative_powers, &sections.native.creative_powers);
        }
        // `Main.mouseColor`'s stored colour seeds the cursor tint
        // (`Main.cs:67199`); `frame.rs`'s per-frame sync replaces it from the
        // live settings, so this is only the pre-first-frame value.
        let cursor_mouse_color = settings.mouse_color;
        // W4-g68: snapshot the packed `Gore_<id>` sheet sizes BEFORE the
        // struct literal moves `lookups` into its field — the gore pool's
        // `Width`/`Height` asset seam reads them (`Gore.cs:44-66`).
        let gore_texture_sizes: std::collections::HashMap<i32, (u32, u32)> = lookups
            .gore_sheets
            .iter()
            .map(|(&id, r)| (id as i32, (r.width, r.height)))
            .collect();
        // a4 L1-4 — `Player.Spawn(PlayerSpawnContext.SpawningIntoWorld)`
        // (`Player.cs:37882-38058`): the C# deserializes at character select
        // and Spawns on world entry. `Player::spawn` above is the constructor
        // + position half; this tail runs AFTER the `.plr` hydration and the
        // `.trplayer` overlay so the loaded `dead`/`respawnTimer` decide the
        // join state and a `statLife <= 0` character is revived — with the
        // 60-tick entry immunity the fresh-spawn path never had.
        if let Some(p) = player.as_mut() {
            let (dead, respawn_timer, last_saved) = loaded_character
                .as_ref()
                .map(|f| (f.dead, f.respawn_timer, f.last_saved_binary))
                .unwrap_or((false, 0, 0));
            p.spawn_into_world(
                dead,
                respawn_timer,
                last_saved,
                crate::player_file::utc_now_binary(),
            );
        }
        // `Player.cs:37889-37894` (`Spawn(SpawningIntoWorld)`): single-player
        // world entry with `unlockedBiomeTorches` registers a fresh
        // `SetDefaults(664)` Torch God kill — `RegisterKill` increments
        // "TorchGod" and `SetKillCountDirectly`'s new-key hook runs the 100%
        // achievement check (`NPCKillsTracker.cs:23-50`).
        // A09-0077 — the `Main.netMode == 0` gate also excludes a Host & Play
        // load (`swap_world` under `menu_server`; the Host role is assigned right
        // after the swap in `start_hosting`) and a pending launch auto-join
        // (`join_target`, netMode 1 in C#), which are not single player.
        let single_player_world_entry =
            matches!(net_role, NetRole::Off) && !hosting_swap && join_target.is_none();
        // A09-0079 — `WorldGen.cs:6779-6782` (`Main.netMode == 0`): after
        // `LoadWorld`, a world whose `anglerWhoFinishedToday` already names
        // this player has today's quest marked finished; the port's SP
        // collapse also sets `angler_quest_turned_in`, which the save uses to
        // rebuild the list, so the hand-in survives the next save (D5-1). The
        // derive is single-player only (`single_player_world_entry`): a client
        // takes the state from message 74, and a Host & Play load is the
        // dedicated-server stand-in, not `netMode == 0`.
        derive_angler_on_load(single_player_world_entry, &mut world, &player_name);
        if single_player_world_entry
            && player.as_ref().is_some_and(|p| p.unlocked_biome_torches)
        {
            app_bestiary.kills.register_kill("TorchGod");
            let _ = loaded_achievements.try_grant_bestiary_100(&app_bestiary);
        }
        // `Main.cs:6763-6765` (`WorldGen.Hooks.OnWorldLoad`): the
        // `AmbienceServer` ctor runs at world load and immediately calls
        // `ResetSpawnTime()`, drawing `Main.rand.Next(600, 7200)` on the
        // global stream (`AmbienceServer.cs:57-59`, `:131-138`). `rngs` was
        // built above (before the `.plr` load, which draws the prefix
        // re-rolls on the same stream) so ambience uses the same world-seeded
        // `NamedRngs` stream (`Main.cs:3212`) and the draw happens before any
        // first-tick consumer.
        //
        // A09-0078 — `WorldFile.cs:781` `NPC.setFireFlyChance()` runs during
        // `LoadWorld`, BEFORE `playWorldCallBack` -> `Spawn` -> `OnWorldLoad`
        // builds the `AmbienceServer`; `LoadWorld` is outside every
        // `SwapRandom`, so its `genRand`/`Main.rand` picks all draw on the
        // bare `Main.rand` (`rngs.global()`). Pay that roll here, in the C#
        // order, before the ambience ctor draw on the same stream (the
        // nightly `start_night_prelude` re-roll still uses `UpdateTime`).
        crate::world_sim::clock::set_firefly_chances(&mut world, rngs.global());
        let mut ambience = crate::ambience::Ambience::new_at_world_load(
            rngs.global(),
            world
                .seeds
                .contains(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY),
        );
        if let Some((ty, seed)) = ambience_pin {
            ambience.forced_spawn_for_tests(ty, -1, seed);
        }
        // A08-0073 — the raw `LastLaunchedVersion` + the 20 legacy `Key*` rows
        // drive `Main.LoadSettings`'s pre-1.3 input-profile migration at the
        // registry hydration point below; captured here because `settings`
        // moves into the `App` literal before `ingame_options`.
        let legacy_last_launched_version = settings.last_launched_version;
        let legacy_profile_binds = settings.legacy_pre_1_3_profile_binds();
        let mut app = App {
            window: None,
            // `Player.cs:37648` `SetTalkNPC(-1)` on the Spawn tail: a fresh
            // `App::new` starts with no dialog; the persistent-App net client
            // install resets the field explicitly (`netglue.rs:6889`).
            talk_npc: None,
            npc_chat_text: String::new(),
            chat_text_override: None,
            tracked_boss: std::cell::Cell::new(None),
            destroyer_hb: std::cell::Cell::new(Vec2::ZERO),
            npc_chat_last_hovered: -1,
            sign_cancel_cache: String::new(),
            sign_inline: None,
            sign_hover: -1, // `Main.cs:2231`
            sign_bubble: false,
            sign_x: 0,
            sign_y: 0,
            shopping_settings: crate::happiness::ShoppingSettings::default(),
            prevent_joja_cola_dialog: false,
            reroll_dryad_text: 0,
            gpu: None,
            renderer: None,
            post: None,
            noise_tex: None,
            noir_noise_tex: None,
            dst_noise_tex: None,
            sand: crate::sand::Sand::new(1),
            dust: {
                // The `Main.dust[6001]` init (`Main.cs:66985`) with the type-34
                // wet probe injected once: `Collision.WetCollision`'s port is
                // `player::wet_collision` (`Dust.cs:248` probe, `S1-E-1`
                // decision 2) — tr-core cannot depend on tr-app.
                let mut dust = tr_core::particles::DustPool::new();
                dust.set_wet_probe(Box::new(crate::player::wet_collision));
                dust
            },
            // `Main.waterStyle` starts 0 (`Main.cs:1204`'s static default);
            // `DrawWaters` (`:57475`) writes it each foreground draw.
            water_style: 0,
            water_mask: None,
            targets: None,
            target_compositor: None,
            capture_frame_buffer: None,
            capture_scaled_buffer: None,
            capture_family: None,
            // `Main.cs:958`: `renderCount = 99` — no layer group until the
            // lighting phase cycle publishes one.
            layer_render_count: 99,
            capture_light_params: None,
            scene_state: tr_core::scene::SceneState::new(),
            sandstorm: tr_core::scene::Sandstorm::new(),
            sandstorm_sky: crate::render::sandstorm_sky::SandstormSky::default(),
            filter_driver: crate::app::filters::FilterDriver::new(),
            world,
            atlas: Some(atlas),
            font_atlas,
            lookups,
            cloud_field,
            sky,
            // `Main` statics initialise `bgAlphaFrontLayer[0] = bgAlphaFarBackLayer[0] = 1`
            // (forest visible from the start).
            bg_style: 0,
            bg_delay: 0,
            // `Main.instantBGTransitionCounter = 2` is the static initializer
            // (`Main.cs:816`); world entry's `Player.Spawn` sets 10
            // (`Player.cs:37917`, applied in `Player::spawn`).
            bg_instant: 2,
            // `Main.BlackFadeIn` (static default 0) and `Main.renderNow`.
            black_fade_in: 0,
            render_now: false,
            bg_alpha_front: {
                let mut a = [0.0; 16];
                a[0] = 1.0;
                a
            },
            bg_alpha_far: {
                let mut a = [0.0; 16];
                a[0] = 1.0;
                a
            },
            forest_hills: world_sim::bg_animation::hills_from_styles(&forest_styles),
            forest_bg_anim: world_sim::bg_animation::ForestBgAnimation::default(),
            bg_flash: world_sim::bg_animation::BackgroundChangeFlash::default(),
            stars,
            player_assets,
            player,
            follow_player,
            player_step: FixedStepper::new(1.0 / 60.0, 8),
            npc_step: FixedStepper::new(1.0 / 60.0, 8),
            npcs,
            npc_assets,
            // `UpdateWorld_SpawnNPCs` runs every world update with no boot
            // cooldown (`Main.cs:17759-17762`, `NPC.cs:311-318`); the menu
            // backdrop uses the same 0 (`flow.rs:6074`).
            npc_timer: 0.0,
            next_worm_id: 1,
            next_npc_uid: 1,
            plant_boss_uid: 0,
            shop_npc: None,
            shop_index: 0,
            shop_stock: Vec::new(),
            shop_sellback: crate::shop::SellbackHelper::default(),
            in_reforge_menu: false,
            // `SetPlayerDataToOutOfClassFields` (`Player.cs:55731-55736`):
            // `_temporaryItemSlots[3]` restores to `Main.reforgeItem`. The
            // write half (`SaveTemporaryItemSlotContents`, `:55659-55684`)
            // stores the live reforge slot, so the pair round-trips.
            reforge_slot: loaded_character
                .as_ref()
                .and_then(|f| f.temp_slots[3])
                .map_or(EMPTY_SLOT, |(k, c, p)| plr_inventory_slot(k, c, p)),
            reforge_favorite: false,
            reforge_cooldown: 0,
            mouse_reforge: false,
            reforge_scale: 0.8, // `Main.cs:2129`
            // W4-f37 — the hair window's boot state: closed, the latches
            // empty, the HSL sliders at their `Main.cs:2631-2637` static
            // defaults (hBar/sBar −1 = "seed on first draw", lBar 1; the
            // −1 seed sentinel for all three is `OpenHairWindow`,
            // `Main.cs:44802-44804`), the grid at 0.
            hair_window: false,
            old_hair_style: 0,
            old_hair_color: [0, 0, 0],
            hair_start: 0,
            hair_h_bar: -1.0,
            hair_s_bar: -1.0,
            hair_l_bar: 1.0,
            hair_buy_hover: false,
            hair_cancel_hover: false,
            hair_grab_slider: 0,
            shop_mood: 1.0,
            npc_chat_portrait_frame_counter: 0,
            discount_available: false,
            shop_closed_flag: false,
            creative_powers,
            game_mode_difficulty_override: None,
            research: crate::research::ResearchTracker::default(),
            play_time_base_ticks,
            play_time_started,
            journey: {
                // `SetPlayerDataToOutOfClassFields` (`Player.cs:55719-55724`):
                // `_temporaryItemSlots[1]` restores to `Main.CreativeMenu`
                // slot 0, the port's sacrifice slot. Slot 2 (`Main.guideItem`)
                // restores to `App.guide_item` in the struct literal below.
                let mut j = ui::journey::JourneyMenu::default();
                if let Some((k, c, p)) = loaded_character.as_ref().and_then(|f| f.temp_slots[1]) {
                    j.sacrifice = plr_inventory_slot(k, c, p);
                }
                j
            },
            #[cfg(feature = "debug")]
            debug_panel: tr_debug::Panel::new(),
            // The played character's `.plr` favourite bitfield hydrates
            // the live slots (BUG-03's play-side half, `Player.cs:55547-55553`
            // write / `:56067-56090` read); a file-less session takes the
            // v14 sidecar's inventory favorite bits (A09-0377).
            favorite_slots: loaded_character.as_ref().map_or_else(
                || loaded_favorite_slots,
                |f| {
                    (0..crate::inv::INV_SLOTS)
                        .filter(|&i| f.inv_favorites & (1 << i) != 0)
                        .collect()
                },
            ),
            play_world: None,
            play_player,
            loaded_player_path,
            world_gen_job: None,
            newly_generated_world: None,
            capture: crate::capture::CaptureManager::default(),
            invasion_spawn_timer: 0.0,
            spawn_no_cycle: false,
            attack_cd: 0.0,
            inventory,
            equip: {
                let mut equip = inv::EquipSlots::empty();
                // `Player.cs:56032-56062` (`Deserialize` at `:55858`): reads
                // the WHOLE 20-slot armour array and the 10 dyes from the
                // `.plr` (`Serialize` at `:55473`, writes `:55535-55546`),
                // plus the five `miscEquips`/`miscDyes` pairs
                // (`:56146-56170`) and the coin/ammo slots of the 58-entry
                // inventory (`:56067-56090`).
                // The `.trplayer` sidecar mirrors only the three armour pieces
                // and the dyes for a file-less session; its overrides follow.
                // Without this block a world with no sidecar loaded an empty
                // kit and the next save wrote the empty slots back over the
                // character file (save-data loss).
                if let Some(file) = loaded_character.as_ref() {
                    // c2318 — the `.plr`'s live armor/dye `favorited` bits
                    // (`Player.cs:56032-56062` read, `:55535-55546` write) are
                    // the loadout-share flags: they override the sidecar's v7
                    // word for a file-backed session (`saveglue.rs` writes
                    // them back from `equip_share_flags`).
                    let mut file_share_flags = 0u32;
                    for (i, (slot, &(kind, prefix, favorited))) in equip
                        .armor
                        .iter_mut()
                        .zip(file.armor.iter())
                        .enumerate()
                    {
                        *slot = plr_inventory_slot(kind, 1, prefix);
                        if favorited {
                            file_share_flags |= 1u32 << i;
                        }
                    }
                    for (j, (slot, &(kind, prefix, favorited))) in equip
                        .dye
                        .iter_mut()
                        .zip(file.dye.iter())
                        .enumerate()
                    {
                        *slot = plr_inventory_slot(kind, 1, prefix);
                        if favorited {
                            file_share_flags |= 1u32 << (crate::inv::ARMOR + j);
                        }
                    }
                    loaded_share_flags = file_share_flags;
                    for (i, &(kind, prefix, dye_kind, dye_prefix)) in
                        file.misc.iter().enumerate()
                    {
                        equip.misc_equips[i] = plr_inventory_slot(kind, 1, prefix);
                        equip.misc_dyes[i] = plr_inventory_slot(dye_kind, 1, dye_prefix);
                    }
                    for (k, &(kind, stack, prefix)) in file
                        .inventory
                        .iter()
                        .skip(INV)
                        .take(inv::COINS)
                        .enumerate()
                    {
                        equip.coins[k] = plr_inventory_slot(kind, stack, prefix);
                    }
                    for (k, &(kind, stack, prefix)) in file
                        .inventory
                        .iter()
                        .skip(INV + inv::COINS)
                        .take(inv::AMMO)
                        .enumerate()
                    {
                        equip.ammo[k] = plr_inventory_slot(kind, stack, prefix);
                    }
                }
                // The `.trplayer` sidecar's v12 20-row armor slots override the
                // file above (the file-less branch carried the full
                // `type prefix favorited` rows, c12847/c12848); the `TR_ARMOR`
                // env below overrides both so the armor layers stay
                // screenshotable without a drag-and-drop flow (vanilla equips
                // through `Player.EquipArmor`).
                for (slot, saved) in equip.armor.iter_mut().zip(armor_slots) {
                    if saved.kind != 0 {
                        *slot = ItemSlot {
                            kind: saved.kind,
                            name: registry::name(saved.kind),
                            count: 1,
                            prefix: saved.prefix,
                        };
                    }
                }
                // `FixLoadedData_EliminiateDuplicateAccessories`
                // (`Player.cs:56524-56542`): a duplicate accessory in the
                // seven accessory rows armor[3..10] turns to air (the social
                // rows armor[10..20] are not deduplicated, c1230).
                for i in 3..10 {
                    if equip.armor[i].kind == 0 {
                        continue;
                    }
                    for j in i + 1..10 {
                        if equip.armor[j].kind == equip.armor[i].kind {
                            equip.armor[j] = crate::item::EMPTY_SLOT;
                        }
                    }
                }
                // The `.trplayer` sidecar's v12 10-row dye slots override the
                // file above (each restores as a single stack — the vanilla
                // keeps dyes at stack 1 in `Player.dye`,
                // `ItemSlot.cs:1182-1187`) with the saved prefix.
                for (slot, saved) in equip.dye.iter_mut().zip(dye_slots) {
                    if saved.kind != 0 {
                        *slot = ItemSlot {
                            kind: saved.kind,
                            name: registry::name(saved.kind),
                            count: 1,
                            prefix: saved.prefix,
                        };
                    }
                }
                // `TR_ARMOR=copper|iron|silver|gold`: equip a full early-metal set
                // at load so the armor layers stay screenshotable without a
                // drag-and-drop flow (vanilla equips through `Player.EquipArmor`).
                if let Some(ids) = crate::env::armor_set() {
                    for (slot, kind) in equip.armor.iter_mut().zip(ids) {
                        if kind != 0 {
                            *slot = ItemSlot {
                                kind,
                                name: registry::name(kind),
                                count: 1,
                                prefix: 0,
                            };
                        }
                    }
                }
                // `TR_SOCIAL_ARMOR=copper|iron|silver|gold`: fill the
                // vanity/social column (`Player.armor[10..12]`) so BUG-18's
                // draw override (`Player.cs:36103-36105`, `GetEffectiveArmor`
                // in `PlayerFrame`; the slots are the social set per
                // `AchievementsHelper.cs:176,257`) is screenshotable
                // without the drag-and-drop flow.
                if let Some(ids) = crate::env::social_armor_set() {
                    for (slot, kind) in equip.armor.iter_mut().skip(10).take(3).zip(ids) {
                        if kind != 0 {
                            *slot = ItemSlot {
                                kind,
                                name: registry::name(kind),
                                count: 1,
                                prefix: 0,
                            };
                        }
                    }
                }
                // `TR_DYE=1007,1015,...`: fill the dye slots positionally - the
                // vanilla equips dyes through the `ItemSlot` swap paths
                // (deferred to the inventory-interaction task), so the plumbing
                // stays screenshotable through the pin.
                for (slot, kind) in equip.dye.iter_mut().zip(crate::env::dye_kinds()) {
                    if kind != 0 {
                        *slot = ItemSlot {
                            kind,
                            name: registry::name(kind),
                            count: 1,
                            prefix: 0,
                        };
                    }
                }
                // `TR_DMOUNT=<kind>`: the saddle-dye stand-in — `miscDyes[3]`
                // (`Player.cs:1478`, the vanilla mount dye slot).
                let dmount = crate::env::misc_dye_mount();
                if dmount != 0 {
                    equip.misc_dyes[3] = ItemSlot {
                        kind: dmount,
                        name: registry::name(dmount),
                        count: 1,
                        prefix: 0,
                    };
                }
                equip
            },
            // `Main.EquipPage`; the page tabs are not clickable yet, so a debug env
            // var selects the page for screenshots (0 = equipment, 2 = misc).
            equip_page: crate::env::parsed_raw("TR_EQUIPPAGE").unwrap_or(0),
            // `TR_EQUIPPAGE` seeds the *selected* page too, so the pin survives
            // the per-frame `SelectEquipPage` resolution below.
            equip_page_selected: crate::env::parsed_raw("TR_EQUIPPAGE").unwrap_or(0),
            dye_swap_counter: 0,
            equip_share_flags: loaded_share_flags,
            loadout_change_time: 0.0,
            loadout_mouse_over: -1,
            selected: 0,
            selection: crate::hotbar::SelectionState::new(),
            block_mouse: false,
            hotbar_scales: {
                let mut s = [0.75; HOTBAR];
                s[0] = 1.0;
                s
            },
            // `TR_CHEST` opens the chest (`OpenChest` sets `playerInventory`,
            // `Player.cs:33517` — chest.rs:409), so the panel + the player
            // inventory draw together.
            inventory_open: crate::env::inv_open() || tr_chest.is_some(),
            craft_filter: None,
            // The panel ships open without a filter (`Open`'s `_filter == null`
            // → `OnActivate` `_openedWithoutFilter = true`).
            craft_opened_without_filter: true,
            craft_filters: crate::craft_filter::FilterBoard::default(),
            bestiary: app_bestiary,
            last_research_version: 0,
            town_rooms,
            shimmered_npcs: crate::town::ShimmeredTownNpcs::from_wld_indices(if sections.from_wld {
                &sections.data.npcs.shimmered
            } else {
                // v28: the native `.trwld` carries the block-A list itself.
                &sections.native.shimmered
            }),
            bestiary_open: crate::env::bestiary_open(),
            // `TR_BESTIARY=<n>` also selects entry n (1-based) for the
            // info-page screenshots; `0`/absent stays on the grid.
            bestiary_selected: crate::env::bestiary_selected().and_then(|n| {
                if (1..=crate::bestiary::ENTRIES.len()).contains(&n) {
                    Some(n - 1)
                } else {
                    None
                }
            }),
            bestiary_ui: crate::ui::bestiary_screen::BestiaryUi::default(),
            bestiary_button_mouse_over: false,
            chat: {
                // `TR_CHAT` opens the chat for the screenshot runs
                // (the vanilla state opens on Enter only).
                let mut chat = chat::ChatMonitor::default();
                if crate::env::chat_open() {
                    chat.open = true;
                    chat.new_text("Belsin was slain...", crate::chat::COLOR_DEATH);
                    chat.new_text("*Belsin rolls a 42", crate::chat::COLOR_SERVER_MESSAGE);
                    chat.new_text("Belsin hello world", [255, 255, 255]);
                }
                chat
            },
            chat_opened_frame: 0,
            achievements: {
                // The condition states load below (the sidecar block).
                loaded_achievements
            },
            // `UIAchievementsMenu`'s overlay state (M6-ACH-2):
            // `TR_ACHIEVEMENTS` opens it for the screenshot runs, the
            // categories all start on (`InitializePage`'s `SetState(true)`).
            achievements_open: crate::env::achievements_open(),
            achievements_scroll: 0.0,
            achievements_order: Vec::new(),
            achievement_advisor_mouse_over: false,
            // `TR_DEBUG_COMMANDS_LIST` opens the debug list for the shot runs
            // (the vanilla opens on `/hh` only).
            debug_commands_open: crate::env::debug_commands_list_open(),
            debug_commands_search: String::new(),
            debug_commands_scroll: 0.0,
            debug_commands_scroll_drag: None,
            debug_commands_back_sounded: false,
            debug_commands_back_faded: false,
            debug_commands_handle_hover: false,
            debug_commands_search_button_hover: false,
            debug_commands_cancel_hover: false,
            debug_commands_click_left: None,
            debug_commands_right_down: false,
            debug_loadouts_open: false, // the tail below runs the real opener
            debug_loadouts: Vec::new(),
            debug_loadouts_search: String::new(),
            debug_loadouts_last_search: String::new(),
            debug_loadouts_scroll: 0.0,
            debug_loadouts_scroll_drag: None,
            debug_loadouts_back_sounded: false,
            debug_loadouts_back_faded: false,
            debug_loadouts_handle_hover: false,
            debug_loadouts_search_button_hover: false,
            debug_loadouts_cancel_hover: false,
            debug_loadouts_click_left: None,
            debug_loadouts_right_down: false,
            world_advanced_glitch: ui::world_creation_advanced::EverythingGlitch::default(),
            world_icon_state: ui::world_select::WorldIconState::default(),
            world_advanced_keep_glitch: false,
            publish_list_keep_scroll: false,
            issue_reporter: ui::reports::GeneralIssueReporter::default(),
            issue_indicator: ui::reports::IssueIndicator::default(),
            // The filter bits default to all-on (`SetState(value: true)`);
            // a shot run can pin a single category through the bitmask.
            achievements_categories: {
                let mask = crate::env::achievements_categories().unwrap_or(0xF);
                [mask & 1 != 0, mask & 2 != 0, mask & 4 != 0, mask & 8 != 0]
            },
            achievements_scroll_drag: None,
            achievements_click_left: None,
            achievements_back_sounded: false,
            achievements_back_faded: false,
            achievements_handle_hover: false,
            // `InGameNotificationsTracker`'s static list starts empty
            // (`InGameNotificationsTracker.cs:109-112`).
            notifications: ui::notifications::NotificationsTracker::default(),
            emotes: {
                // `TR_EMOTES` opens the wheel for the screenshot runs —
                // through the same `OnActivate` rebuild the click arm uses
                // (W4-g54: the page needs its groups, not just the flag).
                let mut sys = emotes::EmoteSystem::default();
                if crate::env::emotes_open() {
                    sys.open();
                    sys.new_bubble(0);
                }
                sys
            },
            emote_scroll_drag: None,
            emotes_click_left: None,
            banners: {
                let mut banners = banners::BannerSystem::default();
                banners.load_pairs(seeded_banners);
                banners.load_claimable_pairs(seeded_claimable);
                banners
            },
            fake_cursor: banners::FakeCursorItem::default(),
            net_stores: netmodules::NetStores::default(),
            town_look_timer: 0.0,
            town_arrival: crate::town_arrival::ArrivalState::new(),
            town_spawn: crate::town_spawn::TownSpawnStatics::default(),
            town_spawn_requests: Vec::new(),
            reuse_delay: 0.0,
            pending_item_reuse: false,
            alt_function_use: 0,
            // `NewCraftingUI.Visible` boots false (`NewCraftingUI.cs:240`):
            // `Player.OpenInventory` does not open the panel, so the first
            // inventory draw takes the closed pair (`Main.cs:41710-41732`,
            // `a02-032`). `TR_CRAFT=1` forces it open for fixtures and
            // `TR_NOCRAFT=1` masks it; an open chest closes it (`OpenChest` →
            // `NewCraftingUI.Close`, `chest.rs:408`).
            crafting_open: boot_crafting_open(
                tr_chest.is_some(),
                crate::env::craft_open(),
                crate::env::no_craft(),
            ),
            // `Main.InGuideCraftMenu` starts false (`Main.cs:1941` inverts to
            // a fresh static): only `NPCChatText_GuideReverseCrafting` sets it.
            in_guide_craft_menu: false,
            // The load-time loot roll (the hoist above), merged with the
            // `TR_CHEST` fixture's own chests (they keep their slots; the roll's
            // anchors append) — the `.trwld` path. A `.wld`'s store is built
            // beside this one, in the hoist above. The chest names ride the
            // `WorldChest` entity (M6-SAVE-1 phase 3's fold), so the old
            // `App.chest_names` side map is gone — the records' names land in
            // `store_from_records`' folded entity directly.
            world_chests,
            chest_scroll_row: 0,
            chest_button_scales: [0.0; ui::chest::BUTTON_COUNT],
            chest_button_hovered: [false; ui::chest::BUTTON_COUNT],
            // `Main.stackSplit`'s cluster — `stackSplit`/`quickCraftStackSplit`/
            // `stackCounter`/`timesTriedToFastStack` start at 0
            // (`Main.cs:1794-1800`), and `stackDelay` matches its field
            // initialiser `= 7` (`Main.cs:1802`, the same value the idle-frame
            // arm re-installs at `:63466-63471`).
            stack_split: 0,
            quick_craft_stack_split: false,
            stack_delay: 7,
            stack_counter: 0,
            super_fast_stack: 0,
            times_tried_to_fast_stack: 0,
            cursor_override: -1,
            chest_default_name: String::new(),
            text_blinker: ui::chest::TextBlinker::default(),
            npc_chat_blinker: ui::chest::TextBlinker::default(),
            coin_slot: crate::ui::coin_slot::CoinSlotState::new(),
        custom_currency_for_savings: crate::custom_currency::CURRENCY_NONE,
            revenge_markers: Vec::new(),
            revenge_tick: 0,
            revenge_next_id: 0,
            menu: menu_state,
            front: None,
            front_backup: None,
            menu_server: false,
            pending_mp_join: false,
            host_pending: false,
            host_world: None,
            players: Vec::new(),
            worlds: Vec::new(),
            front_hint: None,
            front_hover_hit: None,
            world_seed_copied: None,
            front_mouse_down: false,
            front_scroll: 0.0,
            front_scroll_drawn: 0.0,
            char_select_scroll: 0.0,
            world_select_scroll: 0.0,
            front_scroll_drag: None,
            front_scroll_drag_enabled: false,
            front_scroll_handle_hover: false,
            session_draft: None,
            vk_grid: crate::env::vk_grid(),
            settings,
            player_name,
            net: net_role,
            remote_players: HashMap::new(),
            local_id: 0,
            nearby_active_npcs: HashMap::new(),
            net_timer: 0.0,
            net_state: net::client_state::NOT_CONNECTED,
            net_pending_sections: Vec::new(),
            net_info: None,
            server_max_net_players: 255,
            server_remote_endpoint: None,
            platform_users: HashMap::new(),
            net_status_text: String::new(),
            net_status_max: 0,
            net_status_count: 0,
            net_status_flags: 0,
            net_last_recv: Instant::now(),
            net_dropped: false,
            net_dispatch_mode: None,
            net_unacked_teleports: HashMap::new(),
            net_npcs: HashMap::new(),
            net_npcs_dirty: false,
            net_pending_damages: Vec::new(),
            net_te_anchors: HashMap::new(),
            net_npc_states: HashMap::new(),
            net_npc_outbox: Vec::new(),
            net_npc_despawns: Vec::new(),
            net_npc_uid_slot: HashMap::new(),
            net_npc_last_info: HashMap::new(),
            proj_sync: crate::app::net_proj_sync::ProjSync::default(),
            net_proj_outbox: Vec::new(),
            net_proj_prev: HashMap::new(),
            net_sync_cadence_timer: 0.0,
            net_player_presync_timer: 0.0,
            net_player_presync_done: false,
            net_interp_timer: 0.0,
            npc_offset_delay_time: 60,
            net_npc_gen: HashMap::new(),
            net_items: HashMap::new(),
            net_items_dirty: false,
            net_item_last: HashMap::new(),
            net_item_tweaks_outbox: Vec::new(),
            net_instanced_outbox: Vec::new(),
            net_reserved: HashMap::new(),
            net_reserved_age: HashMap::new(),
            counts_as_host: false,
            counts_as_host_slots: [false; 256],
            net_ps_last: net::PlayerState::default(),
    net_controls_state: net::PlayerState::default(),
            net_client_clone: crate::app::net_player_sync::ClientClone::default(),
            net_clone_items: HashMap::new(),
            net_client_counter: 0,
            net_player_outbox: Vec::new(),
            net_armor_last: [0; 20],
            net_play_counter: 0,
            last_item_update: 0,
            net_npc_slots: Vec::new(),
            net_ping_at: None,
            net_ping_waiting: false,
            net_rtt_ms: 0,
            last_ping_pos: Vec2::ZERO,
            last_ping_at: None,
            join_target,
            auto_pass,
            map: Some(world_map),
            map_queue: map::MapUpdateQueue::default(),
            section_manager,
            debug_unlock_map: 0,
            map_grab: None,
            map_wheel_pending: 0.0,
            hotbar_wheel_pending: 0,
            minimap_hover: None,
            minimap_button_flag: None,
            // `Main.mapStyle = 1` (`Main.cs:898`); `TR_MAPSTYLE=<0|1|2>` selects
            // it for screenshots (the `TR_EQUIPPAGE` pattern; an invalid or
            // out-of-range value falls back to 1).
            map_style: crate::env::map_style(),
            team_cooldown: 0,
            pvp_icons_forced: crate::env::pvp_icons(),
            // The decoded PCM cues + wave bank are world-independent: the boot
            // builds one pair and `swap_world` carries it through `mem::take`,
            // so a world entry never decodes the ~645 cues a second time (B17).
            audio,
            music,
            autosave_elapsed: Duration::ZERO,
            autosave_start: None,
            autosave_toon_done: false,
            anim_clock_anchor: None,
            // `SetPlayerDataToOutOfClassFields` (`Player.cs:55711-55718`):
            // `_temporaryItemSlots[0]` restores to `Main.mouseItem` — the
            // read twin of `SaveTemporaryItemSlotContents` (`:55659-55684`),
            // so a cursor item held at save-and-quit comes back on load.
            mouse_item: loaded_character
                .as_ref()
                .and_then(|f| f.temp_slots[0])
                .map_or(EMPTY_SLOT, |(k, c, p)| plr_inventory_slot(k, c, p)),
            mouse_favorited: false,
            // `Main.guideItem` (`Player.cs:55725-55730`): `_temporaryItemSlots[2]`
            // restores the crafting guide slot (audit-4 c1797).
            guide_item: loaded_character
                .as_ref()
                .and_then(|f| f.temp_slots[2])
                .map_or(EMPTY_SLOT, |(k, c, p)| plr_inventory_slot(k, c, p)),
            delay_use_item: false,
            // `releaseQuickMana`/`releaseQuickHeal` start false (not ready,
            // `Player.cs:1752-1754`): the inverted prev-key state seeds true.
            quick_mana_prev: true,
            mouse_npc_index: -1,
            mouse_npc_type: -1,
            ui_left_press: false,
            ui_right_press: false,
            map_left_press: false,
            unity_mouse_over: false,
            capture_left_release: false,
            ui_right_release: false,
            control_throw: false,
            drop_right_edge: false,
            raw_right_press: false,
            no_throw: 0,
            cursor_item_icon_id: 0,
            block_interaction_with_projectiles: 3,
            last_mouse_interface: false,
            chat_mouse_interface: false,
            fullmap_close_mouse_claim: false,
            void_lens_selection: Vec::new(),
            slot_glow: crate::ui::glow::GlowState::default(),
            new_and_shiny: [false; crate::inv::INV_SLOTS],
            // `Main.mouseRightRelease` starts false (`Main.cs:1790`).
            ui_right_release_latch: false,
            ui_left_release: false,
            // `Main.cs:1008`: `buffAlpha = new float[BuffID.Count]` boots
            // zeroed; `DrawInterface_Resources_Buffs` writes 0.4 for empty
            // slots (`:44366`) and `DrawBuffIcon` clamps a draw slot to
            // `[0.4, 1]` (`:44459`, `:44500-44507`).
            buff_alpha: [0.0; crate::buffs::MAX_BUFFS],
            buff_removals: Vec::new(),
            focus_recipe: 0,
            selected_recipe: None,
            craft_last_available: Vec::new(),
            craft_grid_entries: Vec::new(),
            craft_grid_shown: Vec::new(),
            craft_reset_for_guide_item: None,
            craft_scroll: 0.0,
            craft_scroll_drag: None,
            craft_scroll_hover: false,
            nearby_crafting_mouse_over: false,
            current_recipe_being_crafted: -1,
            prevent_craft_click: false,
            pointer: ui::pointer::PointerState::default(),
            pointer_ms: 0.0,
            pointer_event: None,
            mouse_pos: if crate::env::deterministic_pointer_park() {
                Vec2::new(-64.0, -64.0)
            } else {
                crate::env::mouse_pin().unwrap_or(Vec2::ZERO)
            },
            cursor: ui::cursor::CursorState::with_mouse_color(cursor_mouse_color),
            item_icon_cache_pos: Vec2::ZERO,
            item_icon_cache_kind: 0,
            item_icon_cache_time: 0,
            wire_tool_mode: ui::wires_ui::TOOL_MODE_DEFAULT,
            wires_radial: ui::wires_ui::WiresRadial::default(),
            cursor_item_icon_enabled: false,
            cursor_item_icon_text: String::new(),
            cursor_item_icon_push: 0,
            cursor_item_icon_reversed: false,
            os_cursor_hidden: None,
            mine_down: false,
            place_down: false,
            mine_target: None,
            mine_timer: 0.0,
            mine_hardness: 0.0,
            mine_wall_hits: 0,
            mine_crack_styles: crate::render::tile_cracks::CrackStyles::new(),
            mine_crack_rng: tr_core::UnifiedRandom::new(world_seed as i32),
            tile_draw_rand: tr_core::UnifiedRandom::new(world_seed as i32),
            liquid_rand: tr_core::UnifiedRandom::new(world_seed as i32),
            edit_target: None,
            smart_cursor: Default::default(),
            smart_cursor_used: false,
            smart_interact: Default::default(),
            ingame_options: {
                // `TR_OPTIONS` (the M7-UI-4 screenshot fixture): the window opens
                // at boot so `TR_SHOT` captures the panel.
                let mut o = crate::ui::ingame_options::IngameOptions::new();
                o.open = crate::env::ingame_options_open();
                // A08-0073 — `Main.LoadSettings`'s pre-1.3 block
                // (`Main.cs:4838-4880`) seeds the 20 keyboard rows of the boot
                // `CurrentProfile` ("Custom") BEFORE `PlayerInput.Load`
                // (`:4881`), and `ManageVersion_1_3` (`:4882-4891`,
                // `PlayerInput.cs:820-856`) copies each present config `Key*`
                // row into Custom's Keyboard AND KeyboardUI.
                if legacy_last_launched_version <= 162 {
                    let keyboard: Vec<(&str, &str)> = legacy_profile_binds
                        .iter()
                        .map(|(trigger, key, _)| (*trigger, key.as_str()))
                        .collect();
                    o.controls.registry.apply_pre_1_3_keyboard_binds(&keyboard);
                }
                // `PlayerInput.Load` (`PlayerInput.cs:780-818`) from
                // `Main.LoadSettings` (`Main.cs:4881`): the `input
                // profiles.json` registry hydrates at boot (a missing or
                // malformed file keeps the `Initialize` seed).
                if let Some(path) = crate::input_profiles::path() {
                    let _ = o.controls.registry.load_from(&path);
                }
                if legacy_last_launched_version < 165 {
                    let present: Vec<(&str, Option<&str>)> = legacy_profile_binds
                        .iter()
                        .map(|(trigger, key, was_present)| {
                            (*trigger, (*was_present).then_some(key.as_str()))
                        })
                        .collect();
                    o.controls.registry.manage_version_1_3(&present);
                }
                o
            },
            world_path: world_path.clone(),
            dev_break,
            dev_place,
            camera: Vec2::ZERO,
            camera_state: Default::default(),
            camera_modifiers: Default::default(),
            gfx_quality: Default::default(),
            world_events: Default::default(),
            debug_shared: Default::default(),
            stop_timeouts: false,
            event_skies: crate::event_skies::EventSkies::new(world_seed),
            event_skies_accumulator: 0.0,
            zoom: 1.0,
            last_draw_zoom: 1.0,
            zoom_pinned: crate::env::zoom_pinned(),
            debug: crate::env::debug(),
            debug_overlay: false,
            // W4-g21 batch 2 — the F-key diagnostic toggles' boot state: the
            // C# statics default false/0 (`Main.cs:590` drawDiag, `:592`
            // drawRelease, `:728` shouldDrawNetDiagnosticsUI, `:1074`
            // showFrameRate, `:2267` hideUI). The `release*` latches start
            // ARMED: the vanilla's per-update else-arm (`:18678`, `:18702`,
            // `:18730`, `:18751`, `:18792`) sets them true on any key-up
            // frame before the first press, so the first press after launch
            // toggles (c2107); the event-driven port has no idle frame.
            hide_ui: false,
            draw_diag: 0,
            net_diag: false,
            show_frame_rate: false,
            release_ui: true,
            draw_release: true,
            net_release: true,
            frame_release: true,
            rgb_release: true,
            text_backspace_repeat: Default::default(),
            text_backspace_old: false,
            alt_enter_latch: true,
            release_inventory: true,
            all_chest_stack_hover: false,
            inventory_sort_hover: false,
            hotbar_lock_hover: false,
            toggle_acc_hover: -1,
            house_banners: Vec::new(),
            worldgen_debug_open: false,
            worldgen_debug_search: String::new(),
            worldgen_debug_ui: ui::worldgen_debug::OverlayState::default(),
            keys: HashSet::new(),
            physical_keys: HashSet::new(),
            keybinds: crate::input_map::default_binds(),
            map_binds: crate::input_map::default_map_binds(),
            // `Player.releaseMount`/`releaseQuickHeal` start false (not ready,
            // `Player.cs:1752-1762`): the inverted prev-key state seeds true.
            mount_prev: true,
            quick_heal_prev: true,
            // `Main.gamePaused` starts false and `ResetGameCounter` pins
            // `GameUpdateCount` at 65536 (`Main.cs:6725-6728`, the `OnWorldLoad`
            // hook at `:6890`) — both ride this constructor, so a `swap_world`
            // reset is the same write the boot path makes.
            game_paused: false,
            window_focused: true,
            ime_composition: false,
            sign_ime_anchor: None,
            mouse_back_held: false,
            mouse_middle_held: false,
            mouse_forward_held: false,
            game_update_count: 65536,
            stepper: crate::world_stepper::WorldUpdateStepper::new(),
            step_input_down: false,
            step_input_was: false,
            mouse_down: false,
            mouse_prev_down: false,
            mouse_tick_prev: Vec2::ZERO,
            mouse_tick_delta: Vec2::ZERO,
            last_frame: Instant::now(),
            frame_history: VecDeque::with_capacity(256),
            last_stats: tr_render::sprite::RenderStats::default(),
            bench_frames: crate::env::bench_frames(),
            bench_samples: Vec::new(),
            frame_count: 0,
            wheel_accum: (0, 0.0),
            shot_path: crate::env::shot_path().map(PathBuf::from),
            shot_at: crate::env::shot_at().unwrap_or(20),
            atlas_stats,
            combat_texts: Vec::new(),
            popup_texts: crate::popup_text::Pool::default(),
            static_sheets: None,
            fonts_cache: None,
            requested_tile_sheets: Default::default(),
            requested_wall_sheets: Default::default(),
            light: LightMap::new(),
            scratch: DrawScratch::default(),
            tile_stats: TileDrawStats::default(),
            stats_on: crate::env::stats_on(),
            stats_acc: StatsAcc::default(),
            debug_cache: DebugCache::default(),
            light_mode: crate::env::light_mode().unwrap_or(LightMode::Color),
            legacy_light: None,
            // `public static byte mouseTextColor;` (`Main.cs:1784`) has no
            // initialiser, so it starts at 0 and fades in (`:18496-18504`).
            mouse_text_color: 0,
            mouse_text_color_dir: 1,
            // `Main.eclipseLight`/`SmoothedMushroomLightInfluence` start 0
            // (the statics' defaults, `Main.cs:1211`/`:1283`).
            eclipse_light: 0.0,
            mushroom_light_influence: 0.0,
            // `Main.demonTorch = 1f; Main.demonTorchDir = 1` (Main.Initialize).
            demon_torch: 1.0,
            demon_torch_dir: 1.0,
            // `Main.martianLight = 1f; martianLightDir = 1` / `masterColor = 1f;
            // masterColorDir = 1` (Main.Initialize, Main.cs:66831-66834).
            martian_light: 1.0,
            martian_light_dir: 1.0,
            master_color: 1.0,
            master_color_dir: 1,
            // `Main.invAlpha = 1f; Main.invDir = 1f` (`Main.cs:66846-66847`).
            inv_pulse: crate::ui::inv_pulse::InvPulse::default(),
            release_map_style: false,
            // `Main.DiscoR = 255` (Main.Initialize); G/B and the style start at 0.
            disco: [255, 0, 0],
            disco_style: 0,
            light_rng_seed: world_seed | 1,
            anim_time: 0.0,
            time_for_visuals: 0.0,
            liquids: liquids_sim,
            liquid_step: FixedStepper::new(1.0 / 60.0, 8),
            liquid_clock: tr_core::liquid_draw::LiquidAnimClock::default(),
            waterfall: tr_core::waterfall::WaterfallManager::new(),
            waterfall_step: FixedStepper::new(1.0 / 60.0, 8),
            tile_anim: tr_core::drawdata_anim::TileAnimator::new(),
            tile_anim_step: FixedStepper::new(1.0 / 60.0, 8),
            temporary_animations: crate::drawdata_cases_b::TemporaryAnimations::new(),
            critter_cage: false,
            // W4-f14: the cage animator is PROCESS state — constructed
            // once per App with the world-seed warm-up stand-in (the C#
            // seeds Main.rand from DateTime.Now.Ticks, Main.cs:6463).
            cages: tr_core::drawdata_cages::CritterCageAnimator::new(world_seed as i32),
            wiring: tr_core::wiring::Wiring::new(),
            wiring_step: FixedStepper::new(1.0 / 60.0, 8),
            portal_points: [[-1, -1]; 256],
            portal_any_at_all: false,
            portal_cooldown_players: [0; 256],
            portal_cooldown_npcs: [0; 200],
            te_step: FixedStepper::new(1.0 / 60.0, 8),
            growth_step: FixedStepper::new(1.0 / 60.0, 8),
            // M6-SAVE-1f: the tiers ride the World (the worldgen setup roll
            // wrote them there; a loaded save's v11 section restored them),
            // so the runtime copy reads them back instead of the static
            // defaults — the altars' `smash_altar` then advances the same
            // values `save_world` writes out.
            ore_tiers: ore_tiers_seed,
            rain,
            can_show_meteor_fall: false,
            ambient_waterfall,
            ambient_lavafall,
            ambient_lava,
            ambient_counter,
            wind,
            world_tick_step: FixedStepper::new(1.0 / 60.0, 8),
            time_step: FixedStepper::new(1.0 / 60.0, 8),
            world_phase_step: FixedStepper::new(1.0 / 60.0, 8),
            atmo,
            scene_metrics: tr_core::scene::SceneMetrics::new(),
            ambience,
            // W4-f39: the SlimeSky's private stream pins to the world seed
            // (the C# ctor is clock-seeded; the c39 event_skies deviation).
            slime_sky: crate::slime_sky::SlimeSky::new(world_seed),
            lantern_sky: crate::render::lantern_sky::LanternSky::new(world_seed),
            lantern_sky_step: FixedStepper::new(1.0 / 60.0, 8),

            tree_wind_counter: 0.0,
            grass_wind_counter: 0.0,
            sunflower_wind_counter: 0.0,
            sunflower_wind_step: FixedStepper::new(1.0 / 60.0, 8),
            vine_wind_counter: 0.0,
            // `Main.gore = new Gore[601]` (`Main.cs:66990`) — the 600 live
            // slots plus the refuse sentinel; `goreTime` seeds its 600
            // (`Gore.cs:1507-1510`). W4-g68: the packed `Gore_<id>` sheet
            // sizes answer the `TextureAssets.Gore[type].IsLoaded` getters
            // (`Width`/`Height`, `Gore.cs:44-66`) — the falling-leaf liquid
            // probe centres on the source-rect half-size, not the 1f
            // fallback.
            gore: {
                let mut gore = tr_core::gore::GorePool::new();
                gore.set_texture_sizes(gore_texture_sizes);
                gore
            },
            // `Main._ambientWindSys` (`Main.cs:18091`): `new
            // AmbientWindSystem()` — the parameterless `new UnifiedRandom()`
            // field becomes the world-seeded stream (module docs).
            ambient_wind: crate::world_sim::ambient_wind::AmbientWindSystem::new(
                world_seed as i32,
            ),
            entity_lights: crate::entity_lights::EntityLights::default(),
            // `Main.cs:66673-66674` — `essScale = 1f; essDir = -1;`.
            ess_scale: 1.0,
            ess_dir: -1,
            liquid_alpha: [0.0; 15],
            items: Vec::new(),
            // The C# seeds every `SwapRandom` key with the world seed
            // (`Main.cs:3212`); the registry creates them lazily.
            rngs,
            item_step: FixedStepper::new(1.0 / 60.0, 8),
            dust_step: FixedStepper::new(1.0 / 60.0, 8),
            swing: 0.0,
            swing_style: 0,
            swing_kind: 0,
            swing_aim: 0.0,
            shot_fired: false,
            swing_max: 0.0,
            whip_snake_refire: false,
            place_prev_down: false,
            place_released: false,
            mine_prev_down: false,
            mine_released: false,
            item_time: 0.0,
            item_time_max: 0.0,
            tool_time: 0.0,
            hit_tile: tr_core::hit_tile::HitTile::new(),
            hit_replace: tr_core::hit_tile::HitTile::new(),
            pound_release: false,
            mining_can_hit_walls: true,
            coins,
            projectiles: ProjectilePool::new(),
            // `Main.LocalGolfState = new GolfState()` (`Main.cs:6483`).
            golf_state: tr_core::golf_state::GolfState::new(),
            lost_coins: 0,
            lost_coin_string: String::new(),
            death_text: String::new(),
            respawn_skip_frames: 0,
            respawn_skip_available: false,
            // `Main.invasionProgress` static default 0 (`Main.cs:2033`; the
            // load/SaveAndQuit path writes −1, `saveglue.rs`).
            invasion_progress: 0,
            invasion_progress_max: 0,
            invasion_progress_icon: 0,
            invasion_progress_wave: 0,
            invasion_progress_display_left: 0,
            invasion_progress_alpha: 0.0,
            invasion_progress_near: false,
            npc_damage_trackers: crate::npc_damage_tracker::NpcDamageTrackerSet::default(),
            music_pitch: 0.0,
            world_evil_good: 0,
            world_evil_evil: 0,
            world_evil_blood: 0,
            tomb_texts: Vec::new(),
            projectile_step: FixedStepper::new(1.0 / 60.0, 8),
            dev_throw: crate::env::dev_throw(),
            summon_shot: crate::env::summon_shot(),
            world_key: None,
            hell_black_box_bottom: 0.0,
            ug_back: crate::render::bg_styles::UgBackState {
                style: 0,
                old_style: 0,
                transition: 0.0,
            },
        };
        // `UIList.UpdateOrder` at `OnActivate` (`UIAchievementsMenu.cs:190`):
        // seed the retained row-order snapshot from the loaded registry.
        app.achievements_order = ui::achievements::sorted_row_snapshot(&app.achievements);
        // The wiring RNG (`Main.rand` in the C#, `Wiring.cs:811-812`) seeds
        // from the world; vanilla seeds it from the clock (`Main.cs:6744-6747`).
        app.wiring.seed_rand(world_seed | 1);
        // W4-g72: the boot cave-background roll — `WorldGen.RandomizeCaveBackgrounds()`
        // (`Main.cs:6888`, inside `Initialize_AlmostEverything` at `Main.cs:6823`,
        // fired once per process from the splash tail `Main.cs:54029`).
        // A9-5: only this CAVE leg runs; the preceding surface leg
        // `RandomizeBackgrounds(Main.rand)` + the two `treeBGSet1[0] == 173`
        // retries (`Main.cs:6879-6887`) are NOT called. Bounded deviation:
        // the port has already loaded/generated the world before `App::new`,
        // so the C# pre-load surface statics would be overwritten by the
        // load/generation tail anyway (`step_world_tail` writes every surface
        // style, `pipeline.rs:5025`). The only observable gap is the pre-load
        // menu frame (default surface styles), not a loaded/generated world.
        // Before any world load `Main.maxTilesX` is its static initialiser
        // 8401 (`Main.cs:1088-1094`: `rightWorld = 134400f`,
        // `maxTilesX = (int)rightWorld / 16 + 1`), not 0 — the pre-load
        // boot roll takes the else arm (`WorldGen.cs:8171-8175`: three real
        // band draws at 0.25/0.5/0.75 * 8401, not `Next(0,0)`) plus the four
        // distinct styles and the ice/hell/jungle tail. The subsequent load's
        // flags read (`WorldFile.cs:2084-2093`) then OVERWRITES the rolled
        // statics: in the port the load has ALREADY run (`load_world` before
        // `App::new`), so the boot roll's values are dead stores in the C#
        // too — every world carries its persisted (or generation-rolled)
        // arrays.
        // The port therefore does not replay the boot roll: its result was
        // discarded (c2331), and executing it on a dedicated
        // `UnifiedRandom(world_seed)` would neither advance `rngs` (the C#
        // boot roll draws the clock-seeded process `Main.rand` stream) nor be
        // observable anywhere.
        // `WorldFile.cs:164-179` (`SetOngoingToTemps`): the load path RESTORES
        // the schedulers from the file's `_temp*` values — the cultist delay,
        // the party quad + celebrant list, the lantern quad — and never
        // re-derives them from the seed masks. The mask table
        // (`World::reset_event_schedulers`, the port of `ResetTempsToDayTime`)
        // runs only under `SaveNewWorld`'s `resetTime: true`
        // (`WorldFile.cs:851-855`, `:931-934`); a freshly generated world
        // already applies it at generation (`worldgen_job.rs` /
        // `ui/world_creation.rs` call `reset_temps_to_day_time`). The v23
        // `.trwld` flags block persists every scheduler field (`save.rs`
        // writer/reader), so a load must NOT clobber it (a13-save-05-1).
        // `SetOngoingToTemps:169-172`: the sandstorm snapshot the load read out
        // of the flags block (`_tempSandstorm*`, `LoadWorldFlags:2305-2310`)
        // restores the event's live state, exactly as the rain triple above
        // does for `Main.raining`.
        app.sandstorm.happening = app.world.sandstorm_happening;
        app.sandstorm.time_left = app.world.sandstorm_time_left;
        app.sandstorm.severity = app.world.sandstorm_severity;
        app.sandstorm.intended_severity = app.world.sandstorm_intended_severity;
        // The world-load liquid settle (`IO/WorldFile.cs:733-764`): the C#
        // runs `QuickWater` + `WaterCheck` + the `quickSettle` drain + a final
        // `WaterCheck` right after the sections load, before the world goes
        // live. The port's [`App::new`] is the shared boot + `swap_world`
        // construction (the `Main.LoadWorld` tail), so the settle rides here
        // — a swapped world settles exactly as a booted one. `frame_rng` is
        // already caller-pinned by `load_world` (`world.seed_frame_rng`), so
        // the settle's `SquareTileFrame` reset rolls draw the same stream the
        // framing passes seeded; a DRY world consumes zero draws and mutates
        // zero tiles, leaving every save/load round-trip pin unmoved (the
        // re-pin obligation for wet worlds is recorded in ANALYSIS, W4-g47).
        // The merge cues are discarded (the C# `PlayLiquidChangeSound` gate
        // `!isGeneratingOrLoadingWorld` is false during load); the retirement
        // / liquid-death kills resolve into item drops through the same seam
        // the live liquid tick uses.
        //
        // The liquid-staging screenshot fixtures (`TR_POOL` fills a settled
        // rectangle, `TR_SPOUT` builds a suspended fall) stage liquid the C#
        // load settle would drain — the vanilla captures them mid-flow on the
        // live tick instead. They opt out here so the verified S1-G-14 pairs
        // keep their pixels; `TR_NO_SETTLE` is the general A/B escape hatch.
        let staging = crate::env::pool_rect().is_some() || crate::env::spout_xy().is_some();
        if !crate::env::no_settle() && !staging {
            // A09-0256 / `WorldFile.cs:749-780`: the C# raises
            // `WorldGen.isGeneratingOrLoadingWorld` right before the load-time
            // liquid settle and clears it at `:780`, so a panic during the
            // settle gets the `Creating world - ...` crash prefix
            // (`Program.cs:253-262`) and the flag is off during file
            // parse/framing. The guard clears it on every exit (before
            // `setFireFlyChance` at `:781`).
            crate::set_world_gen_crash_context(Some(crate::WorldGenCrashContext {
                seed_text: app.world.seed_text.clone(),
                width: app.world.width,
                height: app.world.height,
                // A09-0255 — `Program.DisplayException` prints the static
                // `WorldGenParam_Evil` (`WorldGen.cs:4214`, default -1), which
                // `WorldFileData.SetAsActive` (`WorldFileData.cs:323-330`) /
                // `LoadWorld` never overwrite with the loaded world's header;
                // the port's load never sets the world-creation static.
                evil: -1,
                expert: matches!(app.world.game_mode, 1 | 2)
                    || app
                        .world
                        .seeds
                        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
            }));
            let _load_crash_ctx = crate::WorldGenCrashContextGuard;
            // W4-g83 contract 2: the load settle's framing dispatch draws the
            // caller-pinned frame_rng (the load-context genRand stand-in, the
            // W4-g47 pin above) - dry worlds consume zero draws either way.
            let mut load_rng = app.world.frame_rng.clone();
            app.liquids.settle_loaded_world(&mut app.world, &mut load_rng);
            app.world.frame_rng = load_rng;
            let _ = app.liquids.drain_merge_events();
            let load_kills = app.liquids.drain_edit_kills();
            world_sim::editing::resolve_liquid_edit_kills(&mut app, load_kills);
        }
        // `WorldFile.cs:781` — `NPC.setFireFlyChance()` (the `A09-0070`
        // bare-`Main.rand` gate, `A09-0078` ordering): the roll was already
        // paid on `rngs.global()` in `App::new` before the ambience ctor draw
        // (the C# order: `LoadWorld` ends at `:781` before `playWorldCallBack`
        // -> `Spawn` -> `OnWorldLoad` constructs `AmbienceServer`); it must
        // NOT run again here, after the settle.
        // `WorldFile.cs:782` — `WorldGen.Skyblock.ScanTiles()` runs right after
        // `NPC.setFireFlyChance()` (781) and before the slime-rain tail
        // (783-786): the low-tiles flag the scene snow/desert thresholds read
        // (W4-g67 `f8c4b659` fold, research/134 R5). Running it here, after
        // the liquid settle (751-780), lets the active-tile counts see the
        // settled world (c2366/c2367).
        app.world.scan_skyblock_low_tiles();
        // `WorldFile.cs:783-786`: the load tail runs
        // `if (Main.slimeRainTime > 0.0) Main.StartSlimeRain(announce: false)`,
        // which sets the live flag and clears the kill count. `StartSlimeRain`
        // keeps a non-zero clock (the re-arm only fires from a spent one), so
        // no RNG is drawn here. It runs after the settle (751-780),
        // `setFireFlyChance` (781) and `ScanTiles` (782) (c2367).
        if app.world.slime_rain_time > 0.0 {
            // C# `clearWorld` (`Main.cs:53643-53651`) leaves the live flags
            // down before `LoadWorld`: `slimeRain = false`,
            // `slimeWarningTime = 0` and `raining = false` (`SetOngoingToTemps`
            // restores the saved `_tempRaining` only AFTER `LoadWorld` returns,
            // `WorldFile.cs:155-160`). The port's `.trwld` persists the runtime
            // `slime_rain` flag, and its `world.raining` is already restored
            // above, so clear the flag and feed the stale pre-restore `false`
            // rain gate exactly as the C# sees them: `StartSlimeRain` then sets
            // `slime_rain = true`, resets `slime_rain_kills = 0` and lets the
            // sky activate (c2332-c2335).
            app.world.slime_rain = false;
            app.world.slime_warning_time = 0;
            // `StartSlimeRain(announce: false)` (`WorldFile.cs:783-786`): a
            // mid-rain save must NOT re-arm the 420-tick warning
            // (`Main.cs:66610-66614` sits inside `if (announce)`; a20-s11-2).
            let started = crate::world_sim::weather::start_slime_rain_announce(
                &mut app.world,
                false,
                false,
                app.rngs.stream(crate::app::RngKey::UpdateTime),
            );
            // `StartSlimeRain`'s early returns (`Main.cs:66580-66583`,
            // `:66597-66600`) skip `SkyManager.Instance.Activate("Slime")`
            // (`:66609`): activate the slime sky only when the rain actually
            // started (c0228).
            if started {
                // a17-slm-01-7 — `StartSlimeRain`'s `Activate("Slime")` inside
                // the load tail (`WorldFile.cs:783-786`): `GenerateSlimes` runs
                // at the load edge instead of the first in-world update, and
                // `was_up = true` consumes the edge so `ambience_phase` does
                // not regenerate with the live camera. The context is the
                // install-time camera — the C# menu-time `Main.screenPosition`
                // is not retained in `App::new` (recorded residual in the
                // report).
                let (_, sh) = app.screen_size();
                let slime_ctx = crate::slime_sky::SlimeSkyCtx {
                    screen_position_y: app.camera.y - sh * 0.5,
                    screen_height: sh,
                    max_tiles_x: app.world.width,
                    max_tiles_y: app.world.height,
                    world_surface: app.world.world_surface,
                };
                app.slime_sky.activate_from_load(&slime_ctx);
            }
        }
        // W4-f45 — `SetOngoingToTemps:163-176`: the cultist delay, the party
        // quad + celebrant list and the lantern quad restore the schedulers'
        // live state from the world payload (the save snapshots them in
        // `saveglue.rs::save_world`). The live list holds `Npc.uid` ids
        // (`world_events.rs`); the native `.trwld` scheduler block carries
        // those uids verbatim, while a `.wld` stores the C# `Main.npc` slots
        // (`whoAmI`, `WorldFile.cs:2289-2294`), so the `.wld` arm maps each
        // slot through the freshly loaded roster (c2338). Both formats run
        // this restore (`WorldFile.cs:164-179`; a13-save-05-1 — no load-time
        // re-derive from the seed masks).
        app.world_events.cultist_delay = app.world.cultist_delay;
        app.world_events.manual_party = app.world.party_manual;
        app.world_events.genuine_party = app.world.party_genuine;
        app.world_events.party_days_on_cooldown = app.world.party_cooldown;
        app.world_events.celebrating_npcs = if sections.from_wld {
            // The loaded roster takes its uids in vec order (the same
            // first-tick assignment `world_sim/npcs.rs` performs), so a
            // celebrant slot resolves to its NPC's stable uid.
            let mut next = app.next_npc_uid;
            for n in app.npcs.iter_mut() {
                if n.uid == 0 {
                    n.uid = next;
                    next += 1;
                }
            }
            app.next_npc_uid = next;
            let mut out = Vec::new();
            for &slot in &app.world.party_celebrants {
                let s = slot.max(0) as usize;
                if let Some(n) = app.npcs.get(s) {
                    out.push(n.uid as usize);
                }
            }
            out
        } else {
            // A09-0156: the v29 native records carry their stable `Npc.uid`,
            // so the `party_celebrants` uid list still names the same NPCs.
            // Only when some record actually has a saved uid (a v29 load) do
            // the records without one take the next free uid and the allocator
            // resume past the highest restored uid; a pre-v29/fresh roster (all
            // zero) keeps the first-tick vec-order assignment untouched.
            if app.npcs.iter().any(|n| n.uid != 0) {
                let mut next = app
                    .npcs
                    .iter()
                    .map(|n| n.uid)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1)
                    .max(1);
                for n in app.npcs.iter_mut() {
                    if n.uid == 0 {
                        n.uid = next;
                        next = next.saturating_add(1);
                    }
                }
                app.next_npc_uid = next;
            }
            app.world
                .party_celebrants
                .iter()
                .map(|&i| i.max(0) as usize)
                .collect()
        };
        app.world_events.lantern_nights_on_cooldown = app.world.lantern_night_cooldown;
        app.world_events.genuine_lanterns = app.world.lantern_night_genuine;
        app.world_events.manual_lanterns = app.world.lantern_night_manual;
        app.world_events.next_night_is_lantern_night =
            app.world.lantern_night_next_night_is_genuine;
        // `WorldGen.cs:3259` — `OnWorldLoad += mysticLogsEvent.StartWorld`:
        // the overworld 488-log scan fills the stump list and
        // `NPC.Spawner.fairyLog` (the port's `mystic_fairy_log`, c27673).
        crate::world_events::start_world_mystic_log(&app.world, &mut app.world_events);
        // `LoadWorldFlags:2172-2173`: the wind target restores BOTH the
        // target and the current (`Main.windSpeedCurrent = windSpeedTarget`).
        // The C# write is unconditional for both formats; every native
        // `.trwld` is v23 (`save::VERSION`), so a loaded world of either
        // format applies its file value — including a genuine `0.0`. A fresh
        // generation stamps the `RandomizeWeather` roll into the same field
        // (`WorldGen.cs:7721-7726`; a20-s35-2), so both paths adopt it: the
        // old `!world_was_loaded` guard kept `Wind::new`'s ±0.8 draw and threw
        // the generation roll away.
        app.wind.speed_target = app.world.wind_speed_target;
        app.wind.speed_current = app.world.wind_speed_target;
        // A09-0012: `-host` (`Main.AutoHost`, `Main.cs:5429-5435`) is applied
        // once by the boot path (`main.rs`, `app.apply_auto_host`) — not here,
        // so `swap_world`'s `App::new` rebuild on Host & Play keeps the live
        // world instead of bouncing back to the character select.
        // `TR_UI=<screen>`: preset the front-end flow state for screenshots (the
        // `TR_PAGE` pattern — the plan Task 5 hook table).
        if let Some(preset) = tr_ui.as_deref().and_then(tr_ui_preset) {
            app.preset_ui(preset);
        }
        // `TR_DEBUG_LOADOUTS_LIST` opens the loadouts overlay through the
        // real opener (the ctor's `PopulateLoadouts` reads the dir).
        if crate::env::debug_loadouts_list_open() {
            app.open_debug_loadouts();
        }
        // c12991 — `Player.Spawn`'s `CheckSpawn(SpawnX, SpawnY)`
        // (`Player.cs:37918-37923`): an invalid bed prints `Game.BedObstructed`
        // / `Game.Bed*` to chat. `Player::spawn` already fell back to the world
        // spawn (silently, before the monitor existed); re-validate here so
        // the join prints the same failure text as the C#.
        if app.player.is_some() {
            if let Some((bx, by)) = app.world.bed_spawn {
                let _ = crate::world_sim::editing::check_bed_spawn(
                    &app.world,
                    bx,
                    by,
                    &mut app.chat,
                );
            }
        }
        // A09-0076 — `if (autoJoin) { menuMode = 1; menuMultiplayer = true; }`
        // (`Main.cs:10953-10957`): an interactive launch `-j`/`-join` boots to
        // the character select; the socket opens on the card pick (`flow.rs`
        // `CharPlay`, `Main.cs:68067-68076`), not in this constructor.
        if defer_auto_join {
            app.enter_front(FrontScreen::CharSelect);
        }
        app
    }
}

/// `SecretSeed.CheckInputForSecretSeed`'s `TextThatWasUsedToUnlock`
/// (`WorldGen.cs:505-506`): `Regex.Replace(worldSeed, "[^a-zA-Z0-9 ]+", "")`
/// — the sanitized unlock string `SecretSeedsTracker.AddSeedToTrack` stores
/// (`SecretSeedsTracker.cs:51`, c0217).
fn secret_seed_unlock_text(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == ' ')
        .collect()
}

/// `WorldGen.Reset`'s seed-flag word for the menu-music ladder
/// (`WorldGen.cs:11141-11149`, `Main.cs:12723-12756`): the running job's
/// resolved `SeedFlags` (REMIX/ZENITH included), OR'd with the loading
/// screen's display booleans for the no-job fallback.
fn menu_seed_flags(
    flags: &ui::world_load::WorldLoadFlags,
    job: Option<tr_core::seeds::SeedFlags>,
) -> tr_core::seeds::SeedFlags {
    use tr_core::seeds::SeedFlags;
    let mut bits = job.map_or(0, |f| f.bits());
    if flags.drunk_world_gen {
        bits |= SeedFlags::DRUNK;
    }
    if flags.not_the_bees {
        bits |= SeedFlags::NOT_THE_BEES;
    }
    if flags.tenth_anniversary_world_gen {
        bits |= SeedFlags::TENTH_ANNIVERSARY;
    }
    if flags.zenith_world {
        bits |= SeedFlags::ZENITH;
    }
    if flags.get_good_world_gen {
        bits |= SeedFlags::FOR_THE_WORTHY;
    }
    if flags.no_traps_world_gen {
        bits |= SeedFlags::NO_TRAPS;
    }
    SeedFlags::from(bits)
}

/// The generation-only `WorldGen` seed statics (`WorldGen.Reset`
/// `WorldGen.cs:11141-11149`, cleared in `Finish` `:22721` and
/// `GenerateWorld`'s finally `:11123-11130`): the running job's flags while
/// the loading screen (`FrontScreen::WorldLoad`) owns generation, empty
/// outside it (A07-0018 / A07-0044 / A07-0045).
pub(crate) fn generation_seed_flags(
    front: Option<&FrontScreen>,
    job_flags: Option<tr_core::seeds::SeedFlags>,
) -> tr_core::seeds::SeedFlags {
    match front {
        Some(FrontScreen::WorldLoad(state)) => menu_seed_flags(&state.flags, job_flags),
        _ => tr_core::seeds::SeedFlags::default(),
    }
}

/// `Main.starGame` (`WorldGen.cs:11238-11241`, `Main.cs:64613-64616`,
/// A07-0105): `WorldGen.Reset` sets it only for the Everything seed while
/// generation runs, and `DrawSunAndMoon` clears it on the first draw outside
/// generation. The live value is the running generation's ZENITH bit — never
/// the persisted `world.seeds` flag (a loaded Zenith world has `starGame`
/// false in C#, so its stars cannot be hit).
pub(crate) fn star_game_active(
    front: Option<&FrontScreen>,
    job_flags: Option<tr_core::seeds::SeedFlags>,
) -> bool {
    generation_seed_flags(front, job_flags).contains(tr_core::seeds::SeedFlags::ZENITH)
}

/// `PlayerInput`'s zoomed HUD pointer (`PlayerInput.cs:1426-1427`, `:2537-2539`,
/// `:2579-2584`): `MouseX = (int)(MouseInfo.X * RawMouseScale.X)` is an `int`
/// field, then `SetZoom_UI` -> `SetZoom_Scaled(1f / Main.UIScale)` writes
/// `Main.mouseX = (int)((float)_originalMouseX * scale)`. The `RawMouseScale`
/// product is truncated before the reciprocal multiply (`c0201`).
fn hud_scaled_pointer(mouse_pos: Vec2, ui_scale: f32) -> Vec2 {
    let inv = 1.0 / ui_scale;
    let x = mouse_pos.x.trunc() * inv;
    let y = mouse_pos.y.trunc() * inv;
    Vec2::new(x as i32 as f32, y as i32 as f32)
}

/// Whether `path` is the port's own world format (`.trwld`) — the one whose
/// player/map sidecars and `save::load` apply. A `.wld` is a retail file: its
/// sections, and only its world file, are the state's home.
pub(crate) fn is_native_trwld(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("trwld"))
}

/// What [`load_world`] hands [`App::new`] beside the `World`: the loaded
/// `.wld`'s section payloads, the format version their load fix-ups gate on,
/// and the native `.trwld`'s own side records (`save::WorldSide` — its v7-v10
/// sections). Exactly one of the two is populated for a given file.
pub(crate) struct WorldSections {
    /// The native `.trwld`'s v7-v10 side records; empty for a `.wld`.
    pub native: save::WorldSide,
    /// The native `.trwld` header format version (`save::parse_with_version`);
    /// 0 for a `.wld` or a fresh world. Gates the pre-v9 sidecar fallbacks.
    pub native_version: u32,
    pub data: wld::sections::SectionData,
    /// `WorldFile._versionNumber`; 0 for a `.trwld` (no version gates apply).
    pub version: i32,
    /// Whether `data` came from a `.wld`'s section table.
    pub from_wld: bool,
    /// Whether the world came from an existing file (either format) rather
    /// than a fresh generation / the front-end backdrop. Distinguishes the
    /// world-load tail (`.wld` version or `.trwld`, which reports `version = 0`)
    /// from a newly generated world, which otherwise looks identical here.
    pub loaded: bool,
}

impl Default for WorldSections {
    fn default() -> Self {
        Self {
            native: save::WorldSide::default(),
            native_version: 0,
            data: wld::sections::SectionData::default(),
            version: 0,
            from_wld: false,
            loaded: false,
        }
    }
}

impl WorldSections {
    /// A native `.trwld`'s side records as the whole payload.
    pub(crate) fn native(native: save::WorldSide) -> Self {
        Self {
            native,
            ..Self::default()
        }
    }
}

/// `BannerSystem.Load` (`BannerSystem.cs:188-212`) — the sparse `(banner,
/// kills)` pairs `App.banners` restores from. A `.wld` reads the dense array
/// the flags block handed the world and re-sparsifies it; a `.trwld`/fresh
/// world reads the native v8 side section. The two are exclusive — an earlier
/// duplicate binding took the native arm for `.wld` and shadowed the world
/// branch, so a retail save loaded zero banners (f2 L1-1).
fn seeded_banner_kills(world: &World, sections: &WorldSections) -> Vec<(i32, i32)> {
    if sections.from_wld {
        world
            .banner_kill_counts
            .iter()
            .enumerate()
            .filter_map(|(banner, &kills)| (kills != 0).then_some((banner as i32, kills)))
            .collect()
    } else {
        sections
            .native
            .banners
            .iter()
            .map(|b| (b.banner, b.kills))
            .collect()
    }
}

/// `WorldGen.cs:6779-6782` (`Main.netMode == 0`): after `LoadWorld`, a world
/// whose `anglerWhoFinishedToday` already names this player has today's quest
/// marked finished. The port's single-player collapse also sets
/// `angler_quest_turned_in`, which the save uses to rebuild the name list, so
/// the loaded hand-in survives the next save (D5-1).
fn derive_angler_finished_from_list(world: &mut World, player_name: &str) {
    if world
        .angler_who_finished_today
        .iter()
        .any(|n| n == player_name)
    {
        world.angler_quest_finished = true;
        world.angler_quest_turned_in = true;
    }
}

/// A09-0079 — the `Main.netMode == 0` gate of `WorldGen.cs:6779-6782`: only
/// the single-player world load derives the finished flag from the saved
/// name list (clients take it from message 74).
fn derive_angler_on_load(single_player: bool, world: &mut World, player_name: &str) {
    if single_player {
        derive_angler_finished_from_list(world, player_name);
    }
}

/// `BannerSystem.Load`'s claimable half (`BannerSystem.cs:203-211`) — the
/// sparse `(banner, count)` pairs `App.banners` restores from. A `.wld` reads
/// the dense `claimableBanners` array the flags block handed the world
/// (`World.banner_claimable`, L1-10); a `.trwld`/fresh world reads the native
/// v18 side section.
fn seeded_banner_claimable(world: &World, sections: &WorldSections) -> Vec<(i32, u16)> {
    if sections.from_wld {
        world
            .banner_claimable
            .iter()
            .enumerate()
            .filter_map(|(banner, &count)| (count != 0).then_some((banner as i32, count)))
            .collect()
    } else {
        sections
            .native
            .banner_claimable
            .iter()
            .map(|b| (b.banner, b.count))
            .collect()
    }
}

/// Loads the world (`save::load` for the port's `.trwld`,
/// `wld::load_with_sections` for the retail `.wld`), applies the `TR_DAY` clock
/// override and frames the loaded tiles and walls — the load half of the
/// startup, verbatim from `main`.
///
/// The three `.wld` sections that are world state (`World.signs`,
/// `World.pressure_plates`, `World.tile_entities`) are applied here in the C#'s
/// `LoadWorld_Version2` order — signs, tile entities, plates — so the loaded
/// world is complete before the framing passes and the `TR_*` hooks run; the
/// App-owned sections ride [`WorldSections`] to `App::new`. The native
/// `.trwld`'s records ride `sections.native` (`save::WorldSide`).
pub(crate) fn load_world(world_path: &Path) -> Result<(World, WorldSections)> {
    // BUG-05/07: the front end boots with no world — vanilla starts in the
    // main menu and loads a world only on `UIWorldListItem.PlayGame`
    // (`:361-377` -> `WorldFile.LoadWorld`, `WorldFile.cs:647`;
    // `Main.ActiveWorldFileData` is constructed non-null at `Main.cs:1991`).
    // The sentinel
    // mirrors the C# title-screen static defaults (`Main.cs:1088-1096`:
    // `rightWorld = 134400f`, `bottomWorld = 38400f`, so
    // `maxTilesX = rightWorld / 16 + 1 = 8401`, `maxTilesY = 2401`) — the
    // 4200x1200 Small dims only appear on the world-creation paths
    // (`Main.cs:5147-5148`) — so the sky/background passes see the same
    // surface/parallax geometry; the tile body is all air, which is what the
    // C# title screen draws anyway (no world tiles — only the sky, clouds and
    // parallax layers). Nothing here is saved: `world_path` is the empty
    // sentinel, so every save route fails at `File::create("")` instead of
    // writing a file.
    if is_front_end_world_path(world_path) {
        let mut world = World::new(String::new(), 8401, 2401);
        world.world_surface = 0.0;
        world.rock_layer = 0.0;
        world.compute_column_surface();
        world.compute_chunks();
        return Ok((world, WorldSections::default()));
    }
    let t0 = Instant::now();
    // `Item.Prefix(byte)` on the TE `ReadExtraData` path (`TEItemFrame.cs:50-51`)
    // reads the tr-app prefix tables through the tr-core decode hook
    // (`prefix::validate_te_prefix`); install it before the `.trwld`/`.wld`
    // readers decode any item triple.
    crate::prefix::install_te_prefix_validator();
    let (mut world, sections) = if is_native_trwld(world_path) {
        // A01-0027: in the defer scope the TE decode keeps the raw wire prefix
        // for prefixable kinds; the `Item.Prefix(byte)` re-roll runs right
        // after the load on the load-time stream (`NamedRngs::global`).
        let (mut world, native, native_version) = {
            let _defer = crate::prefix::defer_te_prefix_reroll();
            save::load_with_version(&world_path)?
        };
        {
            let mut rngs = NamedRngs::new(world.seed as i32);
            crate::prefix::reroll_world_tile_entities(&mut world, rngs.global());
        }
        // `LoadWorld_LastMinuteFixes` -> `FixAgainstExploits` (`WorldFile.cs:
        // 1890-1902`): the native `.trwld` tile entities run the tr-app half
        // (`maxStack` clamp + unrollable-prefix reset, anchors' `FitsItem`
        // re-check) that the `.wld` arm below runs; tr-core's `read_all` ran
        // the banned-kind arm.
        crate::chest::fix_loaded_tile_entities(&mut world);
        crate::chest::on_world_loaded_anchors(&mut world);
        (
            world,
            WorldSections {
                native,
                native_version,
                loaded: true,
                ..WorldSections::default()
            },
        )
    } else {
        // A01-0027: `LoadTileEntities` -> `TileEntity.Read` -> `ReadExtraData`
        // -> `item.Prefix(byte)` (`WorldFile.cs:3377-3392`,
        // `TEItemFrame.cs:50-51`) re-rolls a rejected prefix on the load-time
        // stream. The deferred decode keeps the raw wire byte, and the walker
        // below runs `Item.Prefix(byte)` on the raw section records (file
        // order, before the validity drop, like the C#) on the same
        // `NamedRngs::global` stream the old-rack `Item.Prefix` pass uses.
        let mut loaded = {
            let _defer = crate::prefix::defer_te_prefix_reroll();
            wld::load_with_sections(&world_path)?
        };
        let mut rngs = NamedRngs::new(loaded.world.seed as i32);
        crate::prefix::reroll_wld_tile_entities(
            &mut loaded.sections.tile_entities,
            rngs.global(),
        );
        // `LoadWorld_Version2`: `LoadSigns` (`WorldFile.cs:1812`) →
        // `LoadTileEntities` (`:1834`) → `LoadWeightedPressurePlates`
        // (`:1843`): the world-state halves, in that order.
        tr_core::wld::sections::signs::apply_loaded(&mut loaded.world, &loaded.sections.signs);
        tr_core::wld::sections::tile_entities::apply_loaded(
            &mut loaded.world,
            &loaded.sections.tile_entities,
        );
        // `LoadWorld_LastMinuteFixes` -> `FixAgainstExploits`
        // (`WorldFile.cs:1890-1902`): the tile-entity holders' `maxStack`
        // clamp and unrollable-prefix reset, the tr-app half of
        // `Item.FixAgainstExploit` (tr-core's `on_world_loaded` runs the
        // banned-kind arm).
        crate::chest::fix_loaded_tile_entities(&mut loaded.world);
        crate::chest::on_world_loaded_anchors(&mut loaded.world);
        // A09-0014 / `WorldFile.cs:747` + `:1130-1163`: the parser's
        // `ConvertOldTileEntities` ran BEFORE `apply_loaded` rebuilt the
        // TileEntities books from the section, so its converted mannequin
        // dolls (armour included) and item-less racks were wiped. The C#
        // conversion runs after `LoadWorld_Version2` (`LoadTileEntities`), so
        // re-place the converted entities into the loaded books here (ahead
        // of `apply_old_rack_items`, which completes the rack item).
        wld::apply_old_tile_entities(&mut loaded.world, &loaded.old_tile_entities);
        // `WorldFile.cs:747`'s `ConvertOldTileEntities` ran in the parser; its
        // old weapons-rack arm (`:1137-1164`) hands the raw `int` type/prefix
        // to `TEWeaponsRack.TryPlacing` (`TEWeaponsRack.cs:136-153`) ->
        // `Item.SetDefaults` + `Item.Prefix`, which need the item tables and
        // the load-time `Main.rand` (`NamedRngs::global`, `Item.cs:522`: the
        // load runs outside `isGeneratingOrLoadingWorld`). Complete the item
        // here from the parser's placeholder, on the same load-time stream the
        // TE prefix re-roll pass above already advanced.
        crate::chest::apply_old_rack_items(
            &mut loaded.world,
            &loaded.old_rack_items,
            rngs.global(),
        );
        tr_core::wld::sections::pressure_plates::apply_loaded(
            &mut loaded.world,
            &loaded.sections.pressure_plates,
        );
        (
            loaded.world,
            WorldSections {
                data: loaded.sections,
                version: loaded.version,
                from_wld: true,
                loaded: true,
                ..WorldSections::default()
            },
        )
    };
    // A09-0256: `WorldGen.isGeneratingOrLoadingWorld` is raised only around
    // the load-time liquid settle in `App::new` (`WorldFile.cs:749-780`), not
    // here during file parse/framing; see the settle block there.
    // The identity fallbacks the C# runs at load (W4-c43):
    // * `LoadHeader` (`IO/WorldFile.cs:1978`, GUID branch `:1988-1995`): a
    //   pre-181 `.wld` (no GUID field) gets `UniqueId = Guid.NewGuid()`. That
    //   roll already happened in the `.wld` parser (`wld`'s `new_identity_guid`
    //   arm), so a retail file must NOT be re-rolled here — the parser's GUID
    //   is the C#'s single `Guid.NewGuid` and a v >= 181 file keeps its stored
    //   GUID even when it is Guid.Empty (a15-wld02-6). Only a pre-v18 `.trwld`,
    //   whose header predates the v18 identity block and has no GUID field at
    //   all, reads as absent; a v >= 18 `.trwld` stores its GUID verbatim
    //   (`save.rs` v18 head), so the roll is gated on the header version, not
    //   on the value.
    // * `WorldFileData.GetFileData` (`IO/WorldFile.cs:315-322`) and `LoadHeader`
    //   (`:2072-2075`): only a file whose format carries no LastPlayed field
    //   (a pre-284 `.wld` / pre-v18 `.trwld`) falls back to
    //   `File.GetLastWriteTimeUtc(file)`; a v >= 284 `.wld` keeps the stored
    //   `DateTime.FromBinary` value, 0 (`DateTime.MinValue`) included (c2354).
    let guid_absent = !sections.from_wld
        && sections.native_version < 18
        && world.unique_id == [0u8; 16];
    if guid_absent {
        let mut rng = tr_core::wld::identity_rng();
        let mut guid = [0u8; 16];
        rng.next_bytes(&mut guid);
        guid[7] = (guid[7] & 0x0F) | 0x40;
        guid[8] = (guid[8] & 0x3F) | 0x80;
        world.unique_id = guid;
    }
    // The mtime fallback is gated on the FIELD being absent from the format
    // (`WorldFile.cs:315-322` / `:2072-2075`), not on the stored value being
    // zero: a v >= 284 `.wld` (or v >= 18 `.trwld`) keeps its stored stamp,
    // even `0` (`DateTime.MinValue`) (c2354).
    let last_played_absent = if sections.from_wld {
        sections.version < 284
    } else {
        sections.native_version < 18
    };
    if last_played_absent {
        if let Some(stamp) = tr_core::clock::file_mtime_binary(world_path) {
            world.last_played = stamp;
        }
    }
    // A09-0257 / `WorldFile.cs:729-739`: a pre-141 `.wld` carries no
    // CreationTime and the loader stamps the file's creation time (the `.wld`
    // parser already does this). The native `.trwld` carries CreationTime from
    // v18 (`save.rs` v18 identity block); a pre-v18 file has no such field
    // (parses 0), so mirror the absent-field gate and stamp the OS creation
    // time. A v >= 18 `.trwld` keeps its stored value, 0 included.
    if !sections.from_wld && sections.native_version < 18 {
        if let Some(stamp) = tr_core::clock::file_created_binary(world_path) {
            world.creation_time = stamp;
        }
    }
    log::info!(
        "loaded '{}' {}x{} ({} tiles, {:.1} MB) in {:.0} ms",
        world.name,
        world.width,
        world.height,
        world.tiles.len(),
        world.memory_bytes() as f32 / 1e6,
        t0.elapsed().as_secs_f32() * 1000.0
    );
    // `TR_POOL=tx,ty,w,h,kind`: fill a rectangle with liquid at load (0 water,
    // 1 lava, 2 honey, 3 shimmer) so the honey/shimmer draw passes and the
    // waterfall types stay screenshotable without the biomes that produce them.
    if let Some(v) = crate::env::pool_rect()
        && let Some(vals) = crate::env::tr_nums(&v)
        && vals.len() == 5
        && let Some((tx, ty, x1, y1)) = tr_rect(&vals)
        && let Ok(kind) = i32::try_from(vals[4])
    {
        let kind_flag: u8 = match kind {
            1 => tr_core::tile::FLAG_LIQUID_LAVA,
            2 => tr_core::tile::FLAG_LIQUID_HONEY,
            3 => tr_core::tile::FLAG_LIQUID_SHIMMER,
            _ => 0,
        };
        for x in tx..x1 {
            for y in ty..y1 {
                if let Some(t) = world.tile_mut(x, y) {
                    // A pure liquid cell: the tile body is reset (no FLAG_ACTIVE,
                    // slope, half-brick, actuator or stale frame) and only the
                    // liquid byte plus the kind flags are set; the wall, wall
                    // frame and paint survive (c2356-c2361).
                    tr_pool_cell(t, kind_flag);
                }
            }
        }
        world.revision = world.revision.wrapping_add(1);
    }
    // `TR_PAINT=tx,ty,w,h,paint[,wall]`: paint a rectangle of tiles (and walls
    // with the optional 6th value) at load, so the paint recolor and the wall
    // paint path stay screenshotable without a paint item. paint 29 = shadow,
    // 30 = negative, 31 = illuminant.
    if let Some(v) = crate::env::paint_rect()
        && let Some(vals) = crate::env::tr_nums(&v)
        && (vals.len() == 5 || vals.len() == 6)
        && let Some((tx, ty, x1, y1)) = tr_rect(&vals)
        && let Ok(paint) = u8::try_from(vals[4])
        && let Ok(wall_paint) = u8::try_from(*vals.get(5).unwrap_or(&0))
    {
        for x in tx..x1 {
            for y in ty..y1 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.set_paint(paint);
                }
                if wall_paint != 0 {
                    world.set_wall_paint(x, y, wall_paint);
                }
            }
        }
        world.revision = world.revision.wrapping_add(1);
    }
    // `TR_FILL=tx,ty,w,h,kind[;...]`: fill rectangles with a tile kind at
    // load (the `TR_POOL` shape for tiles) — builds the floor/ceiling rows
    // the wooden set's anchors need; `TR_PAINT` writes paint colours, not
    // tile kinds.
    if let Some(v) = crate::env::fill_rects() {
        apply_tr_fill(&mut world, &v);
    }
    // `TR_PLACE=x,y,kind[,style[,dir]][;...]`: place tile objects through the
    // Phase-2 route (`edit::place_item_tile`, the player's own RMB call) for
    // the object screenshots.
    apply_tr_places(&mut world, &crate::env::place_ops());
    // `TR_TOGGLE=x,y[,n][;...]`: n presses of the Phase-4 interaction
    // dispatcher (`edit::interact_at`) — the door closed→open→closed scenario.
    apply_tr_toggles(&mut world, &crate::env::toggle_ops());
    // `TR_TILES=x,y,kind,fx,fy[;...]`: write tiles with explicit frames at
    // load — the render fixture for the M1.4-TO-4 kinds (the plan stages the
    // scene by direct World writes, not through Phase 1 placement).
    apply_tr_tiles(&mut world, &crate::env::tile_ops());
    // TR_DAY also sets the world clock so NPC day/night logic matches the pinned sky.
    if let Some(d) = crate::env::day_override() {
        let (day_time, time) = crate::env::day_clock(d);
        world.day_time = day_time;
        world.time = time;
    }
    // `TR_MOON=<0..7>` pins `Main.moonPhase` — the night light floor follows it
    // (`Main.cs:63792-63829`), so the full/new-moon A/B stays screenshotable.
    if let Some(p) = crate::env::moon_phase() {
        world.moon_phase = i32::from(p & 7);
    }
    // `TR_TIME=<ticks>` (or `night:<ticks>` / `day:<ticks>`) pins the raw world
    // clock — the dawn/dusk windows and, with the `night:` selector, the night
    // ticks 0..16200 the `TR_DAY` mapping cannot reach (sunrise visibility
    // spans day ticks 0..10800, sunset 43200..54000).
    if let Some((day_time, t)) = crate::env::time_pin() {
        world.time = t;
        world.day_time = day_time;
    }
    // `TR_SUNDIAL=1`/`TR_MOONDIAL=1`: arm the dial fast-forwards at start
    // (BG-21's screenshot pins). The flags only — `sundialing()` would also
    // start the 8-day cooldown and mute the dial glow the shot pair needs.
    if crate::env::sundial_pin() {
        world.fast_forward_to_dawn = true;
    }
    if crate::env::moondial_pin() {
        world.fast_forward_to_dusk = true;
    }
    // `TR_ECHO=tx,ty,w,h`: echo-coat a rectangle — the `invisibleBlock` +
    // `invisibleWall` bits (`WorldGen.paintCoatTile` case 2 / `paintCoatWall`,
    // `WorldGen.cs:44134-44217`) — so the light pass's invisible handling stays
    // screenshotable without a coating item.
    if let Some(v) = crate::env::echo_rect()
        && let Some(vals) = crate::env::tr_nums(&v)
        && vals.len() == 4
        && let Some((tx, ty, x1, y1)) = tr_rect(&vals)
    {
        for x in tx..x1 {
            for y in ty..y1 {
                world.set_invisible_block(x, y, true);
                world.set_invisible_wall(x, y, true);
            }
        }
        world.revision = world.revision.wrapping_add(1);
    }

    let t_frame = Instant::now();
    // The variant reset-roll stream rides the world seed (S1-A-3): vanilla
    // reseeds `Main.rand` from the clock on load (`Main.cs:6744-6747`), the
    // port pins it deterministically.
    world.seed_frame_rng();
    let framed = framing::frame_world(&mut world);
    let tile_frame_ms = t_frame.elapsed().as_secs_f32() * 1000.0;
    let t_walls = Instant::now();
    let walled = framing::frame_walls(&mut world);
    let wall_frame_ms = t_walls.elapsed().as_secs_f32() * 1000.0;
    world.compute_column_surface();
    world.compute_chunks();
    // `WorldGen.Skyblock.ScanTiles()` (`WorldFile.cs:782`) is NOT here: the
    // C# runs it in the load tail after the liquid settle and
    // `NPC.setFireFlyChance()`, so `App::new` owns the call (c2366/c2367).
    // Torches are important tiles; generated saves written before the hotbar existed
    // may lack this bit.
    if world.frame_important.len() > 4 {
        world.frame_important[4] = true;
    }
    let slopes = world
        .tiles
        .iter()
        .filter(|t| t.active() && (t.slope() != 0 || t.half_brick()))
        .count();
    log::info!(
        "framed {framed} tiles in {tile_frame_ms:.0} ms, {walled} walls in {wall_frame_ms:.0} ms, {slopes} slopes"
    );
    log::info!(
        "spawn {},{}, surface {:.1}, rock layer {:.1}, time {:.0} ({})",
        world.spawn_x,
        world.spawn_y,
        world.world_surface,
        world.rock_layer,
        world.time,
        if world.day_time { "day" } else { "night" }
    );
    if sections.from_wld {
        log::info!(
            "wld sections: {} chests, {} signs, {} npcs, {} tile entities, {} plates, {} rooms, {} bestiary kills, {} powers",
            sections.data.chests.len(),
            sections.data.signs.len(),
            sections.data.npcs.town.len(),
            sections.data.tile_entities.len(),
            sections.data.pressure_plates.len(),
            sections.data.town_rooms.len(),
            sections.data.bestiary.kills.len(),
            sections.data.creative_powers.records.len(),
        );
    }
    Ok((world, sections))
}

// --- Deterministic load hooks for the object screenshots --------------------
//
// `TR_FILL=tx,ty,w,h,kind[;...]` fills rectangles with a tile kind at load
// (the `TR_POOL` shape for tiles): it builds the floor/ceiling rows the
// wooden set's anchors need — `TR_PAINT` writes paint colours, not tile kinds.
//
// `TR_PLACE=x,y,kind[,style[,dir]][;...]` places tile objects through the
// Phase-2 route (`edit::place_item_tile`, the same call the player's RMB
// takes), semicolon-separated so one screenshot can hold several objects.
//
// `TR_TOGGLE=x,y[,n][;...]` presses the Phase-4 interaction dispatcher
// (`edit::interact_at`) n times at one tile — the closed→open→closed door
// scenario.
//
// `TR_TILES=x,y,kind,fx,fy[;...]` writes single cells with explicit frames —
// the render fixture for the M1.4-TO-4 kinds (sunflower 2x4, pots, clay pot,
// herbs, piles, planter box), staged without the placement route.

/// Checked load-hook rectangle (`tx,ty,w,h` from `vals[0..4]`) returning the
/// half-open cell extent `(tx, ty, tx+w, ty+h)`: every token must fit `i32`
/// and the far edge must not overflow (`i32::try_from` + `checked_add`, the
/// `TR_PLACE`/`TR_TILES` convention documented in `env::tr_nums`) — `None`
/// drops the whole group (c2355).
fn tr_rect(vals: &[i64]) -> Option<(i32, i32, i32, i32)> {
    let tx = i32::try_from(*vals.first()?).ok()?;
    let ty = i32::try_from(*vals.get(1)?).ok()?;
    let tw = i32::try_from(*vals.get(2)?).ok()?;
    let th = i32::try_from(*vals.get(3)?).ok()?;
    Some((tx, ty, tx.checked_add(tw)?, ty.checked_add(th)?))
}

/// One `TR_POOL` cell: a pure liquid cell (the tile body is reset — no
/// `FLAG_ACTIVE`, slope, half-brick, actuator or stale frames) carrying the
/// liquid byte and the kind flag; the wall, wall frame and paint survive
/// (c2356-c2361).
fn tr_pool_cell(t: &mut tr_core::tile::Tile, kind_flag: u8) {
    let (wall, wall_frame, paint) = (t.wall, t.wall_frame, t.paint());
    *t = tr_core::tile::Tile {
        wall,
        wall_frame,
        liquid: 255,
        flags: kind_flag,
        ..Default::default()
    };
    t.set_paint(paint);
}

fn apply_tr_fill(world: &mut World, v: &str) {
    let mut touched = false;
    for group in v.split(';') {
        let Some(nums) = crate::env::tr_nums(group) else {
            continue;
        };
        if nums.len() != 5 {
            continue;
        }
        let Some((tx, ty, x1, y1)) = tr_rect(&nums) else {
            continue;
        };
        let Ok(kind) = u16::try_from(nums[4]) else {
            continue;
        };
        for x in tx..x1 {
            for y in ty..y1 {
                if let Some(t) = world.tile_mut(x, y) {
                    // A fresh solid cell, the way worldgen writes one.
                    *t = tr_core::tile::Tile {
                        kind,
                        ..Default::default()
                    };
                    t.flags |= tr_core::tile::FLAG_ACTIVE;
                }
            }
        }
        touched = true;
    }
    if touched {
        world.revision = world.revision.wrapping_add(1);
    }
}

fn apply_tr_places(world: &mut World, ops: &[crate::env::TrPlace]) {
    for op in ops {
        let ok = edit::place_item_tile(world, op.x, op.y, op.kind, op.style, op.dir);
        log::info!(
            "TR_PLACE {},{} kind {} (style {}, dir {}) -> {}",
            op.x,
            op.y,
            op.kind,
            op.style,
            op.dir,
            if ok { "placed" } else { "refused" }
        );
    }
    if !ops.is_empty() {
        world.revision = world.revision.wrapping_add(1);
    }
}

fn apply_tr_tiles(world: &mut World, ops: &[crate::env::TrTile]) {
    let mut touched = false;
    for op in ops {
        for dy in 0..op.h {
            for dx in 0..op.w {
                let (x, y) = (op.x + dx, op.y + dy);
                if op.kind >= 0 {
                    let kind = op.kind as u16;
                    // Every fixture kind is `Main.tileFrameImportant` in vanilla
                    // (`Main.cs:7415/:7632/:7663-7685`), so the written frames
                    // survive the post-hook `frame_world` even when the save's
                    // table lacks the bit.
                    if (kind as usize) < world.frame_important.len() {
                        world.frame_important[kind as usize] = true;
                    }
                }
                let Some(t) = world.tile_mut(x, y) else {
                    continue;
                };
                if op.kind < 0 {
                    // The clear: air, no wall — a blank stage cell.
                    *t = tr_core::tile::Tile::default();
                    touched = true;
                    continue;
                }
                let kind = op.kind as u16;
                *t = tr_core::tile::Tile {
                    kind,
                    frame_x: op.fx,
                    frame_y: op.fy,
                    ..Default::default()
                };
                t.flags |= tr_core::tile::FLAG_ACTIVE;
                touched = true;
            }
        }
        if op.kind >= 0 {
            log::info!(
                "TR_TILES {},{} kind {} frame ({},{}) {}x{}",
                op.x,
                op.y,
                op.kind,
                op.fx,
                op.fy,
                op.w,
                op.h
            );
        }
    }
    if touched {
        world.revision = world.revision.wrapping_add(1);
    }
}

fn apply_tr_toggles(world: &mut World, ops: &[crate::env::TrToggle]) {
    // W4-g83: the dev toggle's door-cleanup dispatch rides one fresh
    // world-seed stream (the load-time genRand stand-in) hoisted out of the
    // press and op loops: repeated presses continue the same stream instead
    // of replaying an identical one.
    let mut dev_rng = tr_core::UnifiedRandom::new(world.seed as i32);
    for op in ops {
        for _ in 0..op.n {
            // No player exists at load: `direction` is 1 (right-facing) and
            // no entity can block the door cells.
            let hit = edit::interact_at(world, op.x, op.y, 1, &|_, _| false, &mut dev_rng);
            match hit {
                edit::TileInteraction::None => {
                    log::info!("TR_TOGGLE {},{} -> none", op.x, op.y)
                }
                edit::TileInteraction::StationInteract { kind } => {
                    log::info!("TR_TOGGLE {},{} -> station probe ({kind})", op.x, op.y)
                }
                edit::TileInteraction::DoorOpened { object_drops } => log::info!(
                    "TR_TOGGLE {},{} -> opened ({} drops)",
                    op.x,
                    op.y,
                    object_drops.len()
                ),
                edit::TileInteraction::DoorClosed { object_drops } => log::info!(
                    "TR_TOGGLE {},{} -> closed ({} drops)",
                    op.x,
                    op.y,
                    object_drops.len()
                ),
                edit::TileInteraction::DoorBlocked { object_drops } => log::info!(
                    "TR_TOGGLE {},{} -> blocked ({} drops)",
                    op.x,
                    op.y,
                    object_drops.len()
                ),
                edit::TileInteraction::DialStarted { sundial } => log::info!(
                    "TR_TOGGLE {},{} -> {} started",
                    op.x,
                    op.y,
                    if sundial { "sundial" } else { "moondial" }
                ),
                edit::TileInteraction::DialRefused => {
                    log::info!("TR_TOGGLE {},{} -> dial refused", op.x, op.y)
                }
                edit::TileInteraction::CandleToggled => {
                    log::info!("TR_TOGGLE {},{} -> candle toggled", op.x, op.y)
                }
                edit::TileInteraction::RightClickToggle { kind, .. } => {
                    log::info!("TR_TOGGLE {},{} -> right-click toggle ({kind})", op.x, op.y)
                }
                edit::TileInteraction::ChairSit { .. } => {
                    log::info!("TR_TOGGLE {},{} -> chair sit", op.x, op.y)
                }
                edit::TileInteraction::BedSleep { .. } => {
                    log::info!("TR_TOGGLE -> bed sleep (no player at load)")
                }
                edit::TileInteraction::BedInteract { set_spawn, .. } => log::info!(
                    "TR_TOGGLE {},{} -> bed ({})",
                    op.x,
                    op.y,
                    if set_spawn {
                        "spawn half"
                    } else {
                        "sleep half"
                    }
                ),
                edit::TileInteraction::ClockRead { text } => {
                    log::info!("TR_TOGGLE {},{} -> clock {text}", op.x, op.y)
                }
                // M7-EXTRACT-1: the extractinator's item-anchored arm has no
                // load-time meaning (no held item) — the dispatch only reports
                // the tile kind.
                edit::TileInteraction::Extractinator => {
                    log::info!("TR_TOGGLE {},{} -> extractinator", op.x, op.y)
                }
                // W4-e28: the station-buff grant needs the player's buff
                // slots (none at load) — the dispatch only reports the row.
                edit::TileInteraction::StationBuff { buff_type, .. } => {
                    log::info!("TR_TOGGLE {},{} -> station buff {buff_type}", op.x, op.y)
                }
                edit::TileInteraction::BankOpen { bank } => {
                    log::info!("TR_TOGGLE {},{} -> bank {bank}", op.x, op.y)
                }
                edit::TileInteraction::HitSwitch { x, y } => {
                    log::info!("TR_TOGGLE {},{} -> switch {x},{y}", op.x, op.y)
                }
                edit::TileInteraction::MonolithToggle { x, y } => {
                    log::info!("TR_TOGGLE {},{} -> monolith {x},{y}", op.x, op.y)
                }
                // A06-0002: the weapon rack 334 / gem lock 440 / six TE arms
                // need the player's inventory and tile-entity store (none at
                // load) — the dispatch only reports the row.
                edit::TileInteraction::WeaponRackUse { x, y } => {
                    log::info!("TR_TOGGLE {},{} -> weapon rack {x},{y}", op.x, op.y)
                }
                edit::TileInteraction::GemLockUse { x, y, gem, .. } => {
                    log::info!("TR_TOGGLE {},{} -> gem lock {x},{y} gem {gem:?}", op.x, op.y)
                }
                edit::TileInteraction::TileEntityUse { x, y, kind } => {
                    log::info!("TR_TOGGLE {},{} -> tile entity {kind} {x},{y}", op.x, op.y)
                }
            }
        }
    }
    if !ops.is_empty() {
        world.revision = world.revision.wrapping_add(1);
    }
}

impl App {
    /// l8-assets L8-3 — the safe-point half of the C# lazy tile/wall load.
    /// `TileDrawing.cs:531-533` (`if (!TextureAssets.Tile[type].IsLoaded)
    /// Main.instance.LoadTiles(type);`) and `WallDrawing.cs:118` load the one
    /// image inline at first draw. The port packs every world tile/wall into
    /// one atlas at load, so a type placed after that build has no sheet:
    /// the draw pass records it in [`assets::Lookups::missing_tiles`] /
    /// `missing_walls`, and this runs before the next frame's draw. It
    /// re-scans `assets::usage` (which now includes the placed cells; the
    /// draw-time swap kinds 84/105 ride `build_atlas_inner` unconditionally),
    /// repacks the world half, re-uploads the atlas and rebuilds `Lookups`.
    /// A kind is attempted once per repack generation (`requested_*`) so an
    /// absent file cannot repack every frame; a successful repack resets it
    /// except for kinds still used in the world with no sheet (the negative
    /// cache), so a type that was absent at repack time and is re-placed later
    /// gets another attempt. The new type appears a frame later than in C#
    /// (documented deviation, ANALYSIS "Deliberate deviation — the lazy
    /// tile/wall sheet repack lags one frame").
    pub(crate) fn ensure_world_sheets(&mut self) {
        let mut needed = false;
        // Kinds newly negative-cached by THIS call; rolled back on every
        // failure arm below so a transient repack error is retried next frame
        // instead of permanently suppressing the kinds (C0696).
        let mut added_tiles: Vec<u16> = Vec::new();
        let mut added_walls: Vec<u16> = Vec::new();
        for &kind in &self.lookups.missing_tiles {
            if self.requested_tile_sheets.insert(kind) {
                added_tiles.push(kind);
                needed = true;
            }
        }
        for &wall in &self.lookups.missing_walls {
            if self.requested_wall_sheets.insert(wall) {
                added_walls.push(wall);
                needed = true;
            }
        }
        if !needed {
            // Drop the repeated misses so the draw's set stays small.
            self.lookups.missing_tiles.clear();
            self.lookups.missing_walls.clear();
            return;
        }
        // Headless tests / captures have no renderer texture to replace.
        if self.gpu.is_none() {
            for kind in added_tiles {
                self.requested_tile_sheets.remove(&kind);
            }
            for wall in added_walls {
                self.requested_wall_sheets.remove(&wall);
            }
            return;
        }
        let Some(content) = assets::content_dir() else {
            for kind in added_tiles {
                self.requested_tile_sheets.remove(&kind);
            }
            for wall in added_walls {
                self.requested_wall_sheets.remove(&wall);
            }
            return;
        };
        let mut static_cache = self.static_sheets.take();
        let mut fonts_cache = self.fonts_cache.take();
        let built = build_atlas_reusing_static(
            &mut self.world,
            &content.join("Images"),
            &mut static_cache,
            &mut fonts_cache,
        );
        // The decoded halves are world-independent: carry them back even on
        // failure, exactly like `swap_world`.
        self.static_sheets = static_cache;
        self.fonts_cache = fonts_cache;
        let Ok((atlas, new_font_atlas, lookups, atlas_stats)) = built else {
            // Roll back this call's negative-cache entries: a failed repack
            // must be retried for the same kinds on the next frame.
            for kind in added_tiles {
                self.requested_tile_sheets.remove(&kind);
            }
            for wall in added_walls {
                self.requested_wall_sheets.remove(&wall);
            }
            log::warn!("l8-assets: the lazy world-sheet repack failed");
            return;
        };
        let font_atlas = new_font_atlas.or_else(|| self.font_atlas.take());
        // A repack moves every sheet's UV, so rebuild the three
        // atlas-derived tables exactly as `App::new` does. (CloudField reads
        // `lookups` live and carries no UVs of its own.)
        self.sky = make_sky_assets(&atlas, &self.world);
        self.player_assets = make_player_assets(&atlas);
        self.npc_assets = make_npc_assets(&atlas);
        if let Some(gpu) = self.gpu.as_ref() {
            let mut renderer = SpriteRenderer::new(gpu, &atlas, 8, font_atlas.as_ref());
            renderer.set_dye_params(
                gpu,
                &crate::dye::dye_params()
                    .iter()
                    .map(|p| tr_render::sprite::DyeParam {
                        mode: p.mode,
                        sat: p.sat,
                        _pad: p._pad,
                        color: p.color,
                        secondary: p.secondary,
                    })
                    .collect::<Vec<_>>(),
            );
            self.renderer = Some(renderer);
            // A09-0080 — the fresh `SpriteRenderer` starts with an empty world
            // range; drop the cached `WorldFrameKey` so the next draw cannot
            // take the `begin_frame_keep_world()` cache hit against it (a
            // key-equal frame, e.g. paused/frozen clocks, would draw no
            // terrain).
            self.world_key = None;
        }
        self.font_atlas = font_atlas;
        self.atlas = Some(atlas);
        self.lookups = lookups;
        self.atlas_stats = atlas_stats;
        // c2368: the repack rebuilt `Lookups` from the world's CURRENT tile/wall
        // usage, so a type requested earlier that was absent at repack time has
        // no slot in the new lookups. Keep the negative cache only for kinds
        // still used in the world with no sheet; drop the rest so a re-placed
        // type triggers another repack (C# checks `TextureAssets.Tile[type].
        // IsLoaded` on every draw, `TileDrawing.cs:535-538`).
        let (tile_ids, wall_ids) = assets::usage(&self.world);
        let lookups = &self.lookups;
        self.requested_tile_sheets.retain(|kind| {
            tile_ids.contains(kind)
                && !matches!(lookups.tiles.get(*kind as usize), Some(Some(_)))
        });
        self.requested_wall_sheets.retain(|wall| {
            wall_ids.contains(wall)
                && !matches!(lookups.walls.get(*wall as usize), Some(Some(_)))
        });
        log::info!("l8-assets: repacked the world half for a lazily drawn tile/wall");
    }
}

/// Builds the sprite atlas and the sheet lookups from the world's used tile
/// and wall types plus the UI fonts — the atlas+fonts half of the startup.
/// Builds the sprite atlas and `Lookups` with the world-independent halves cached
/// across calls — the world-swap fast path. `static_cache` holds the decoded static sheets (moved
/// in and back out, no pixel copy) and `fonts_cache` the glyph tables; both are
/// world-independent, so a swap only re-decodes the world's own tile/wall
/// sheets. A cached font build returns `None` for the page texture: the caller
/// keeps the `FontAtlas` it already uploaded.
pub(crate) fn build_atlas_reusing_static(
    world: &mut World,
    assets_dir: &Path,
    static_cache: &mut Option<Vec<tr_render::atlas::AtlasImage>>,
    fonts_cache: &mut Option<assets::FontTables>,
) -> Result<(
    Atlas,
    Option<tr_render::FontAtlas>,
    assets::Lookups,
    (u32, u32, usize, usize),
)> {
    build_atlas_inner(world, assets_dir, static_cache, fonts_cache)
}

fn build_atlas_inner(
    world: &mut World,
    assets_dir: &Path,
    static_cache: &mut Option<Vec<tr_render::atlas::AtlasImage>>,
    fonts_cache: &mut Option<assets::FontTables>,
) -> Result<(
    Atlas,
    Option<tr_render::FontAtlas>,
    assets::Lookups,
    (u32, u32, usize, usize),
)> {
    let (mut tile_ids, wall_ids) = assets::usage(&world);
    // The hotbar can place these even when the loaded world does not use them yet.
    tile_ids.insert(4); // torch
    tile_ids.insert(7); // copper ore
    // Draw-time sheet swaps: a harvested alchemy herb (tile 83) draws
    // `Tiles_84` (`TileDrawing.cs:1470-1474`, `key.TileType = 84`) and the
    // Statue Mimic draws `Tiles_105`; neither kind is ever an active world
    // cell, so `assets::usage` never yields them and the lazy repack could
    // not add them either.
    tile_ids.insert(84);
    tile_ids.insert(105);
    // `TR_POSE=sit|sleep` writes the chair/bed beside the spawn after the
    // usage scan — the pose pin's sheets ride along.
    if crate::env::pose_set() {
        tile_ids.insert(15); // chair
        tile_ids.insert(79); // bed
    }
    log::info!(
        "world uses {} tile types and {} wall types",
        tile_ids.len(),
        wall_ids.len()
    );

    let t1 = Instant::now();
    // Only the world's own sheets depend on the world; the static half and the
    // retail fonts are re-decoded at boot and reused by every swap (BUG-21: the
    // Play froze for ~1.4 s re-decoding ~7 000 sheets and ~1–2 s more on the
    // fonts, all of them already in memory). `world ++ static ++ font` is the
    // pre-split list's order, so the atlas layout and every UV are unchanged.
    let mut images = assets::load_world_sheets(&assets_dir, world, &tile_ids, &wall_ids)?;
    let world_len = images.len();
    let cached = static_cache.take();
    let static_reused = cached.is_some();
    let static_sheets = match cached {
        Some(tail) => tail,
        None => assets::load_static_sheets(&assets_dir),
    };
    let static_len = static_sheets.len();
    images.extend(static_sheets);
    // K9-13: each directory pack's own `icon.png` (the C# `CreateIcon`'s
    // `Texture2D.FromStream`). User data, so it is not part of the
    // world-independent `static_sheets` cache; the atlas packs it once per boot.
    images.extend(crate::resource_pack::icon_images());
    let cached_fonts = fonts_cache.take();
    let fonts_reused = cached_fonts.is_some();
    let (tables, font_atlas) = match cached_fonts {
        Some(t) => {
            // Straight back in: the cache is world-independent and the next swap
            // must hit it too.
            *fonts_cache = Some(t.clone());
            (t, None)
        }
        None => {
            let loaded = assets::load_fonts();
            let t = loaded.tables();
            *fonts_cache = Some(t.clone());
            (t, loaded.atlas)
        }
    };
    log::info!(
        "{} static sheets ({}), fonts ({})",
        static_len,
        if static_reused { "reused" } else { "decoded" },
        if fonts_reused { "reused" } else { "decoded" }
    );
    let font = tr_render::atlas::font_sheet();
    images.push(font.0);
    log::info!(
        "decoded {} sheets in {:.0} ms",
        images.len(),
        t1.elapsed().as_secs_f32() * 1000.0
    );

    let t2 = Instant::now();
    // `build_ref` borrows the sheets, so the static half survives the packing:
    // the tail is split back off the packed list and refills the cache (the boot
    // path's too, so the first Play skips the re-decode as well).
    let mut atlas = Atlas::build_ref(&images, 8192);
    let tail: Vec<_> = images.drain(world_len..world_len + static_len).collect();
    *static_cache = Some(tail);
    log::info!(
        "atlas {}x{} ({:.1} MB, {} sheets) in {:.0} ms",
        atlas.width,
        atlas.height,
        atlas.memory_bytes() as f32 / 1e6,
        atlas.sheets.len(),
        t2.elapsed().as_secs_f32() * 1000.0
    );
    // W4-g71 atlas budget guard: a rolled non-default surface style can overflow
    // the 8192 px strict-GPU bound. Revert the offending biome styles to slot-0
    // (deterministic, `assets::fit_bg_styles_to_atlas`) and rebuild. The static
    // half + font are world-independent, so the candidate height is measured
    // over `bg trial ++ static ++ font` through the cheap `packed_height` (no
    // pixel copies). B05: the budget is the tallest PAGE LAYER (`page_height`),
    // NOT the virtual `rows * page_height` grid height — a multi-page atlas is
    // expected and still fits every layer on an 8k GPU. The C# avoids this by
    // drawing surface bgs outside the tile atlas (S1-G-13); until that lands,
    // the revert keeps the atlas in bounds.
    if atlas.page_height > 8192 {
        let static_sheets = static_cache.as_deref().unwrap_or(&[]);
        let font_img = tr_render::atlas::font_sheet();
        // Decode each candidate bg sheet once across the trials (the guard
        // recomputes the set per revert; re-decoding the XNB each time would
        // multiply the boot cost). Missing sheets decode to `None` and drop.
        let mut bg_decode_cache: std::collections::HashMap<i32, Option<tr_render::atlas::AtlasImage>> =
            std::collections::HashMap::new();
        // `packed_height` only reads a sheet's name/size/layout; the RGBA is
        // never touched. Clone the trial entries WITHOUT their pixel buffers —
        // the old `.cloned()` copied the whole ~500 MB static set once per
        // revert trial (up to nine times), which dominated the world-swap
        // build (`test_the_second_atlas_build_reuses_the_static_half`).
        let dims_only = |img: &tr_render::atlas::AtlasImage| tr_render::atlas::AtlasImage {
            name: img.name.clone(),
            width: img.width,
            height: img.height,
            rgba: Vec::new(),
            layout: img.layout,
        };
        // J5 (c3-sky review F9) + N1: the trial must see the WHOLE world half
        // the loader actually packs, not just `bg ++ static ++ font` — but the
        // ROLLED `Background_<id>` style sheets must be excluded, because the
        // per-trial `bg_ids` supplies them. Including them made the trial
        // `rolled ∪ reverted`; `packed_height` keeps the first (rolled) copy,
        // so the revert could never shrink the pack and the revert branch was
        // dead. `bg_guard_fixed_sheets` drops exactly the rolled names.
        let rolled_bg_ids = assets::world_bg_sheet_ids(world);
        let world_fixed_dims: Vec<tr_render::atlas::AtlasImage> =
            assets::bg_guard_fixed_sheets(&images[..world_len], &rolled_bg_ids)
                .into_iter()
                .map(dims_only)
                .collect();
        // K9-13: the pack icons are part of the real page too (the first build
        // appends them); measure them in the trial as well, hoisted so the
        // per-trial closure does not re-decode them (a19).
        let icon_dims: Vec<tr_render::atlas::AtlasImage> =
            crate::resource_pack::icon_images().iter().map(dims_only).collect();
        let reverted = assets::fit_bg_styles_to_atlas(
            assets::BgStyleBytes::from_world(world),
            |bg_ids| {
                let mut trial: Vec<tr_render::atlas::AtlasImage> = Vec::new();
                for &id in bg_ids {
                    let entry = bg_decode_cache.entry(id).or_insert_with(|| {
                        assets::load_png(
                            assets_dir,
                            &format!("Background_{id}"),
                            tr_render::SheetLayout::Raw,
                        )
                        .ok()
                    });
                    if let Some(img) = entry {
                        trial.push(dims_only(img));
                    }
                }
                trial.extend(world_fixed_dims.iter().cloned());
                trial.extend(static_sheets.iter().map(dims_only));
                trial.push(dims_only(&font_img.0));
                trial.extend(icon_dims.iter().cloned());
                Atlas::packed_height(&trial, 8192)
            },
            8192,
        );
        if !reverted.is_empty() {
            // c2372: a render-only mask, NOT `World::set_surface_bg_style` —
            // the `*_bg_style` fields are persisted by save.rs / `.wld` /
            // net info (C# never resets them for rendering, `WorldFile.cs:
            // 1336-1342`). The render lookups (`surface_bg_style` / `*_bg()`)
            // fall back to slot-0 for these slots, matching the rebuilt atlas.
            world.revert_surface_bg_for_atlas(&reverted);
            log::warn!(
                "atlas overflow: reverted background style slots {reverted:?} to slot-0 for the atlas (saved styles kept)"
            );
            // Rebuild the world half with the reverted styles; the static half
            // and font are unchanged, so re-pack the same decoded tail.
            let mut rebuilt = assets::load_world_sheets(assets_dir, world, &tile_ids, &wall_ids)?;
            rebuilt.extend(static_cache.as_deref().unwrap_or(&[]).iter().cloned());
            rebuilt.push(font_img.0);
            // The overflow rebuild must keep the resource-pack icons the first
            // build appended (`resource_pack::icon_images`), or `Lookups::build`
            // cannot resolve `pack_icons` on an overflowing world.
            rebuilt.extend(crate::resource_pack::icon_images());
            atlas = Atlas::build_ref(&rebuilt, 8192);
            // a19: the trial baseline is icon-accurate now, but re-check the
            // rebuilt page layer — if the revert did not bring it under 8192,
            // the strict-GPU bound is still blown and must be reported.
            if atlas.page_height > 8192 {
                log::warn!(
                    "atlas still {} px tall after the slot-0 revert; strict 8k GPUs may refuse it",
                    atlas.page_height
                );
            }
        } else {
            // B05: a single page LAYER above 8192 px is a genuine strict-GPU
            // problem; the old `rows * page_height` measurement fired this
            // warning on healthy multi-page layouts, so the message now names
            // the actual layer height.
            log::warn!(
                "atlas page layer is {} px tall (> 8192); strict 8k GPUs may refuse it",
                atlas.page_height
            );
        }
    }

    let lookups = assets::Lookups::build(
        &atlas,
        tile_ids
            .iter()
            .map(|&id| (id, assets::image_name_for_tile(id))),
        wall_ids
            .iter()
            .map(|&id| (id, assets::image_name_for_wall(id))),
        tables.ui,
        tables.item,
        tables.death,
        tables.combat_text,
        tables.combat_crit,
    );

    let atlas_stats = (
        atlas.width,
        atlas.height,
        atlas.memory_bytes(),
        atlas.sheets.len(),
    );
    Ok((atlas, font_atlas, lookups, atlas_stats))
}

/// The world-dump diagnostics: `TR_DUMP_TILES` prints the raw tile grid and
/// the `TR_SCAN_*` family locates the densest liquid/torch/self-lit 40x40
/// windows, for deterministic screenshots.
pub(crate) fn log_world_diagnostics(world: &World) {
    if crate::env::dump_tiles() {
        let cx = crate::env::dump_x().unwrap_or(world.width / 2);
        let cy = crate::env::dump_y().unwrap_or(world.spawn_y + 12);
        for y in cy..cy + 8 {
            let mut line = String::new();
            for x in cx..cx + 16 {
                let t = world.tile(x, y).copied().unwrap_or_default();
                line.push_str(&format!(
                    "{}:{}:{}/{}/w{}L{} ",
                    if t.active() { t.kind } else { 999 },
                    t.slope(),
                    t.frame_x,
                    t.frame_y,
                    t.wall,
                    t.liquid
                ));
            }
            log::info!("row {y}: {line}");
        }
    }
    if crate::env::scan_water() {
        // Finds the densest 40x40 window of liquid cells, for flow/liquid screenshots.
        // The map edges (oceans) are skipped so the inland lake wins.
        const STEP: i32 = 40;
        let mut best = (0usize, 0i32, 0i32);
        let mut y = 300;
        while y + STEP < world.height {
            let mut x = 300;
            while x + STEP < world.width - 300 {
                let mut n = 0usize;
                for yy in y..y + STEP {
                    for xx in x..x + STEP {
                        if world.tile(xx, yy).is_some_and(|t| t.liquid > 0) {
                            n += 1;
                        }
                    }
                }
                if n > best.0 {
                    best = (n, x, y);
                }
                x += STEP;
            }
            y += STEP;
        }
        log::info!(
            "densest liquid window: {} at {},{} -> TR_CAM={},{}",
            best.0,
            best.1,
            best.2,
            best.1 + STEP / 2,
            best.2 + STEP / 2
        );
    }
    if crate::env::scan_torch() {
        // Finds the densest 40x40 window of torches, for lighting-mode screenshots.
        const STEP: i32 = 40;
        let mut best = (0usize, 0i32, 0i32);
        let mut y = 0;
        while y + STEP < world.height {
            let mut x = 0;
            while x + STEP < world.width {
                let mut n = 0usize;
                for yy in y..y + STEP {
                    for xx in x..x + STEP {
                        if world
                            .tile(xx, yy)
                            .is_some_and(|t| t.active() && t.kind == 4)
                        {
                            n += 1;
                        }
                    }
                }
                if n > best.0 {
                    best = (n, x, y);
                }
                x += STEP;
            }
            y += STEP;
        }
        log::info!(
            "densest torch window: {} at {},{} -> TR_CAM={},{}",
            best.0,
            best.1,
            best.2,
            best.1 + STEP / 2,
            best.2 + STEP / 2
        );
    }
    // `TR_SCAN_LIGHT`: finds the 40x40 tile window with the most self-lit tiles
    // (torches, glowing mushrooms, lava...) so screenshots can target a lit cave.
    if crate::env::scan_light() {
        const STEP: i32 = 40;
        let bounds = crate::env::scan_y().unwrap_or((0, world.height));
        let mut best = (0usize, 0i32, 0i32);
        let mut y = bounds.0.max(0);
        while y + STEP < bounds.1.min(world.height) {
            let mut x = 0;
            while x + STEP < world.width {
                let mut n = 0usize;
                for yy in y..y + STEP {
                    for xx in x..x + STEP {
                        let t = world.tile(xx, yy).copied().unwrap_or_default();
                        if !t.active() {
                            continue;
                        }
                        // The index guard must bound the `EMISSIVE` read too:
                        // a corrupt kind is skipped, not a panic.
                        let emissive = (t.kind as usize) < td::TILE_COUNT && {
                            let e = td::EMISSIVE[t.kind as usize];
                            e[0].max(e[1]).max(e[2]) > 0.2
                        };
                        if emissive || t.liquid_kind() == tr_core::tile::LiquidKind::Lava {
                            n += 1;
                        }
                    }
                }
                if n > best.0 {
                    best = (n, x, y);
                }
                x += STEP;
            }
            y += STEP;
        }
        log::info!(
            "brightest 40x40 window: {} tiles at {},{} -> TR_CAM={},{} (tiles)",
            best.0,
            best.1,
            best.2,
            best.1 + STEP / 2,
            best.2 + STEP / 2
        );
    }
}

/// The atlas diagnostics: `TR_CHECK_FRAMES` warns about near-empty tile and
/// wall frames, `TR_ATLAS_DUMP` writes the atlas PNG and logs key sheet rects.
pub(crate) fn log_atlas_diagnostics(atlas: &Atlas, lookups: &assets::Lookups) {
    if crate::env::check_frames() {
        for (kind, slot) in lookups.tiles.iter().enumerate() {
            let Some(tt) = slot else { continue };
            if let Some(rect) = atlas.sheet(&tt.sheet) {
                let fx = rect.plain_frame.0.max(0) as u32;
                let fy = rect.plain_frame.1.max(0) as u32;
                let mut opaque = 0;
                for y in 0..16u32 {
                    for x in 0..16u32 {
                        // `pixels` is page-major with a per-page row stride; decode
                        // through the atlas so the index uses `page_width`, not the
                        // virtual `width` (atlas.rs:441 / 464).
                        let i = atlas.sample_offset(rect, fx + x, fy + y) + 3;
                        if atlas.pixels[i] >= 250 {
                            opaque += 1;
                        }
                    }
                }
                if opaque < 200 {
                    log::warn!(
                        "tile {kind} ({}) plain frame is {opaque}/256 opaque",
                        tt.sheet
                    );
                }
            }
        }
        for (wall, slot) in lookups.walls.iter().enumerate() {
            let Some(tt) = slot else { continue };
            if let Some(rect) = atlas.sheet(&tt.sheet) {
                let fx = rect.plain_frame.0.max(0) as u32;
                let fy = rect.plain_frame.1.max(0) as u32;
                let mut opaque = 0;
                for y in 0..16u32 {
                    for x in 0..16u32 {
                        // Page-major decode (atlas.rs:464), see the tile loop above.
                        let i = atlas.sample_offset(rect, fx + x, fy + y) + 3;
                        if atlas.pixels[i] >= 250 {
                            opaque += 1;
                        }
                    }
                }
                if opaque < 200 {
                    log::warn!(
                        "wall {wall} ({}) plain frame is {opaque}/256 opaque",
                        tt.sheet
                    );
                }
            }
        }
    }

    if let Some(path) = crate::env::atlas_dump() {
        // `pixels` is page-major with a per-page row stride (`page_width`, NOT the
        // virtual `width`), so assemble the layers onto the virtual grid first and
        // save that one PNG (atlas.rs:225-234).
        let pw = atlas.page_width as usize;
        let ph = atlas.page_height as usize;
        let vw = atlas.width as usize;
        let cols = atlas.page_cols.max(1) as usize;
        let page_stride = pw * ph * 4;
        let mut grid = vec![0u8; vw * atlas.height as usize * 4];
        for p in 0..atlas.page_count as usize {
            let base = p * page_stride;
            let col = p % cols;
            let row = p / cols;
            for y in 0..ph {
                let src = base + y * pw * 4;
                let dst = ((row * ph + y) * vw + col * pw) * 4;
                grid[dst..dst + pw * 4].copy_from_slice(&atlas.pixels[src..src + pw * 4]);
            }
        }
        image::save_buffer(
            &path,
            &grid,
            atlas.width,
            atlas.height,
            image::ColorType::Rgba8,
        )
        .ok();
        log::info!("atlas dumped to {path}");
        for name in [
            "Tiles_0",
            "Tiles_1",
            "Tiles_2",
            "Wall_1",
            "Background_0",
            "LiquidSlope_0",
            "Liquid_0",
            "Misc/water_0",
        ] {
            if let Some(s) = atlas.sheet(name) {
                log::info!(
                    "{name}: atlas rect {}x{} at {},{} plain {:?}",
                    s.width,
                    s.height,
                    s.x,
                    s.y,
                    s.plain_frame
                );
            }
        }
    }
}

/// The no-world boot sentinel: an empty path [`load_world`] turns into the
/// front-end's backdrop world. Empty is deliberate: every save route joins it
/// with `with_extension`, which is a no-op for an empty path, so a title-screen
/// Quit cannot create a world/`.map` file anywhere (the `File::create("")`
/// calls fail instead).
pub(crate) fn front_end_world_path() -> PathBuf {
    PathBuf::new()
}

/// True for [`front_end_world_path`] — the front-end boot with no world.
pub(crate) fn is_front_end_world_path(path: &Path) -> bool {
    path.as_os_str().is_empty()
}

/// The first-run/debug stand-in world. Vanilla boots to the main menu with
/// **no** world loaded until the player presses Play
/// (`UIWorldListItem.PlayGame`, `:361-377` → `WorldFile.LoadWorld`,
/// `WorldFile.cs:647`; `Main.ActiveWorldFileData` is constructed non-null at
/// `Main.cs:1991`), so the production path returns [`front_end_world_path`]: the front end draws
/// over the animated backdrop and `Main.LoadWorlds`' list (the saves dir) is
/// whatever the player actually has. Only the explicit debug/demo pins
/// (`TR_SEED`, `TR_REGEN`) still generate the pre-baked `Terrustaria` world;
/// `TR_WORLD=<path>` bypasses this function entirely (`main.rs`'s argv path).
pub(crate) fn terrstaria_world() -> Result<PathBuf> {
    // BUG-05/07: no auto-generated stand-in on a fresh install. The demo
    // world stays reachable behind the explicit pins.
    if crate::env::seed().is_none() && !crate::env::regen() {
        return Ok(front_end_world_path());
    }
    // The fixed debug/demo pin is an *existing-world lookup*, not a new-world
    // creation: `save::world_path_in_dir` runs `GetWorldPathFromName`'s
    // duplicate walk (K5-2), so using it here would mint a fresh
    // `Terrustaria2.trwld` on every run once the base file exists. The literal
    // name needs no sanitizer.
    let path = save::default_world_dir()
        .context("cannot resolve Documents/My Games/Terrustaria")?
        .join("Terrustaria.trwld");
    let regen = crate::env::regen();
    if !path.exists() || regen {
        let seed = crate::env::seed().unwrap_or(1);
        let t = Instant::now();
        // `GenOptions::default()` carries no seed flags — no remix table.
        let mut chest_stock = crate::chest_gen::chest_stock_hook(seed, false);
        let mut chest_prefix_sweep = crate::chest_gen::chest_prefix_sweep_hook();
        let mut world = worldgen::generate_with_chest_sweep(
            &worldgen::GenOptions {
                seed,
                ..Default::default()
            },
            Some(&mut chest_stock),
            Some(&mut chest_prefix_sweep),
            Some(crate::registry::item_rare),
        );
        // `WorldFile.CreateMetadata` (`IO/WorldFile.cs:604-608`): the
        // generated demo world carries a created-world identity — CreationTime,
        // WorldGeneratorVersion and a v4 GUID (the `WorldId` already rode the
        // pipeline's Reset draw, `WorldGen.cs:11364`).
        tr_core::wld::stamp_created_identity(&mut world, &mut tr_core::wld::identity_rng());
        // The gen-time chest loot rides the save's native v7 section (S1-A-4).
        let side = save::WorldSide {
            chests: world.chests.clone(),
            // W4-g38 C5 / a01-s64-1: the gen-time starter town NPCs ride the
            // save's native section (the SpawnStarterNPCs pass). The ledger
            // the pass fills is `world.gen_npcs` (the single starter roster;
            // vanilla netIDs; `starter_npcs.rs:168`), decoded here through
            // `kind_from_net_id` exactly as the load
            // materialisation in [`App::new`] does. A record stores the port's
            // internal kind id (`NpcKind::to_u16`) and the top-left position;
            // the ledger carries `NPC.NewNPC`'s bottom-centre anchor, so shift
            // by the kind's size. Kinds the bestiary lacks skip (same as the
            // load path).
            npcs: world
                .gen_npcs
                .iter()
                .filter_map(|rec| {
                    let (kind, _) = crate::npc::kind_from_net_id(rec.kind as i32)?;
                    let (w, h) = kind.size();
                    Some(save::NpcRecord {
                        kind: kind.to_u16(),
                        // `getNewNPCName`: a fixed key (the anniversary arms)
                        // resolves through the language table, otherwise the
                        // rolled category pick.
                        given_name: if rec.given_name_key.is_empty() {
                            starter_npc_name(rec.kind, rec.name_roll, rec.name_variation)
                        } else {
                            crate::lang::text(rec.given_name_key)
                        },
                        x: rec.x - w * 0.5,
                        y: rec.y - h,
                        // The ledger's `NPC.homeless` bit (A08-0171):
                        // `SpawnStarterNPCs` and the frozen-finish /
                        // error-world rewrites set it true; only the default
                        // dungeon's Old Man is housed (`DungeonUtils.cs:1677`).
                        homeless: rec.homeless,
                        home_x: rec.home_x,
                        home_y: rec.home_y,
                        // -1 is the "untouched" sentinel; the C# `SaveNPCs`
                        // writes 0 for a default `townNpcVariationIndex`.
                        variation_index: rec.variation.max(0),
                        // Starter records are never `homelessDespawn`.
                        homeless_despawn: false,
                        // A09-0156: the gen-time ledger has no assigned uids.
                        uid: 0,
                    })
                })
                .collect(),
            ..Default::default()
        };
        save::save(&path, &world, &side)?;
        log::info!(
            "generated '{}' (seed {seed}) in {:.0} ms -> {}",
            world.name,
            t.elapsed().as_secs_f32() * 1000.0,
            path.display()
        );
    }
    Ok(path)
}

/// Locates the bundled retail `Content` directory: next to the executable first (the
/// release layout), then the project tree.
pub(crate) fn find_content_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok();
    let mut candidates = Vec::new();
    if let Some(exe) = exe.as_ref().and_then(|p| p.parent()) {
        candidates.push(exe.join("assets/Content"));
        candidates.push(exe.join("../../assets/Content"));
    }
    candidates.push(PathBuf::from("assets/Content"));
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/Content"));
    candidates.into_iter().find(|p| p.join("Images").is_dir())
}

/// `SpawnCtx` from the pieces a world-sim stage holds at hand (the C# reads
/// the `Main` statics directly; the port's stages keep disjoint field
/// borrows, so the front-state/pause flags, the camera and the quality cap
/// arrive separately — `App::spawn_ctx` is the whole-App convenience).
/// `screen` is the UI size the C# cull rect uses verbatim (`Dust.cs:97-101`)
/// and `camera` the view's world-px centre.
///
/// `screen_position` is the UNSCALED origin: `Main.screenPosition =
/// PlayerFocusedScreenPosition()` = focused − `Camera.UnscaledSize*0.5`
/// (`Main.cs:64278-64281`) and `Camera.UnscaledSize = (Main.screenWidth,
/// Main.screenHeight)` (`Graphics/Camera.cs:10`) restored by
/// `PlayerInput.SetZoom_Unscaled` (`PlayerInput.cs:2559`) is NEVER divided by
/// the zoom — the zoom lives only in `GameViewMatrix.Zoom`'s translation
/// (`SpriteViewMatrix.cs:149-154`). So the C# dust cull rect is
/// `camera - screen*0.5`, zoom-independent (a13-mod-03-1);
/// `Dust.NewDust`'s rect is `Dust.cs:103`. `_zoom` is kept in the signature
/// only for the existing call sites (every caller passes its zoom
/// positionally) and is deliberately unused here.
pub(crate) fn spawn_ctx_from(
    game_menu: bool,
    game_paused: bool,
    camera: Vec2,
    screen: Vec2,
    _zoom: f32,
    max_dust_to_draw: i32,
) -> tr_core::particles::SpawnCtx {
    tr_core::particles::SpawnCtx {
        game_menu,
        game_paused,
        generating: false,
        screen_position: camera - screen * 0.5,
        screen_size: screen,
        max_dust_to_draw,
    }
}

#[cfg(test)]
pub(crate) mod tr_hooks {
    use super::*;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// Serializes env-var mutation across the binary's parallel test threads:
    /// `load_world`'s pins are process-global reads, so any test that sets or
    /// removes a `TR_*` variable must hold this lock for the whole call.
    pub(crate) static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Runs `f` with `name` set to `value`, then removes it — the `TR_PLACE`/
    /// `TR_TOGGLE`/`TR_TILES` parsers moved into `crate::env` as env-reading
    /// accessors, so these tests drive the same read the load path does
    /// (`ENV_LOCK` above serializes the mutation).
    pub(crate) fn with_pin<T>(name: &str, value: &str, f: impl FnOnce() -> T) -> T {
        with_env_pins(&[(name, Some(value))], f)
    }

    /// Runs `f` with each `(name, value)` pin applied (`None` removes the
    /// variable), then restores every variable's previous value (or removes
    /// it): `USERPROFILE` is read live by `tr_core::save`'s path builders and
    /// `TR_SUNDIAL`/`TR_MOONDIAL` may be pre-set, so a test that pins a
    /// variable must not leave the rest of the binary (or a parallel test)
    /// without it. `ENV_LOCK` serializes the mutation.
    pub(crate) fn with_env_pins<T>(pins: &[(&str, Option<&str>)], f: impl FnOnce() -> T) -> T {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let previous: Vec<(&str, Option<std::ffi::OsString>)> =
            pins.iter().map(|(name, _)| (*name, std::env::var_os(name))).collect();
        // Edition 2024: env mutation is `unsafe` (a parallel reader could
        // observe a half-update); the ENV_LOCK above is that serialization.
        for &(name, value) in pins {
            match value {
                Some(value) => unsafe { std::env::set_var(name, value) },
                None => unsafe { std::env::remove_var(name) },
            }
        }
        let out = f();
        for (name, old) in previous {
            match old {
                Some(v) => unsafe { std::env::set_var(name, v) },
                None => unsafe { std::env::remove_var(name) },
            }
        }
        out
    }

    /// The played `.plr` IS the character: `App::new` hydrates its look
    /// (`Player.cs:55882` hair / `:55937` skinVariant / `:56003-56009` colours) and inventory
    /// (`:56067-56090`) onto the spawned player, instead of keeping the fresh
    /// spawn's default look and the boot kit (dirt/stone/torch/shuriken). A
    /// created character's file carries only the three copper tools.
    #[test]
    fn the_played_plr_supplies_the_inventory_and_look() {
        let dir = crate::test_world_helpers::test_scratch("plr-hydration");
        std::fs::create_dir_all(&dir).unwrap();
        let plr = dir.join("Hero.plr");
        let mut file = crate::player_file::PlayerFileWrite {
            name: "Hero".into(),
            hair: 42,
            hair_color: [11, 22, 33],
            skin_variant: 4,
            eye_color: [44, 55, 66],
            undershirt_color: [77, 88, 99],
            ..Default::default()
        };
        // `Player.cs:55079-55083`: the fresh ctor's only starter items.
        file.inventory[0] = (3507, 1, 0); // Copper Shortsword
        file.inventory[1] = (3509, 1, 0); // Copper Pickaxe
        file.inventory[2] = (3506, 1, 0); // Copper Axe
        crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");

        let mut world = World::new("plr".into(), 200, 300);
        world.world_surface = 200.0;
        world.rock_layer = 240.0;
        world.seed = 42;
        world.compute_column_surface();
        let app = App::new(
            settings::Settings::default(),
            world,
            WorldSections::native(save::WorldSide::default()),
            dir.join("Hero.trwld"),
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            Some(plr.clone()),
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        let p = app.player.as_ref().expect("the player spawns");
        // The look (the four fields the live struct models).
        assert_eq!(p.hair, 42, "`Player.hair` (`:55882`)");
        assert_eq!(p.hair_color, [11, 22, 33], "`hairColor` (`:56003`)");
        assert_eq!(p.skin_variant, 4, "`skinVariant` (`:55937`)");
        assert_eq!(p.eye_color, [44, 55, 66, 255], "`eyeColor` (`:56005`)");
        assert_eq!(
            p.under_shirt_color,
            [77, 88, 99, 255],
            "`underShirtColor` (`:56007`)"
        );
        // The inventory is the `.plr`'s three tools, not the boot kit.
        assert_eq!(app.inventory[0].kind, 3507);
        assert_eq!(app.inventory[1].kind, 3509);
        assert_eq!(app.inventory[2].kind, 3506);
        assert_eq!(app.inventory[0].count, 1);
        assert_eq!(app.inventory[3].kind, 0, "no dirt/stone/torch/shuriken");
        assert!(app.inventory[4..].iter().all(|s| s.kind == 0));
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a13-216 — the played `.plr` owns `CurrentLoadoutIndex` + the three
    /// stored sets (`Player.cs:56444-56452`, `EquipmentLoadout.cs:47-61`):
    /// `App::new` hydrates them onto the live Player even with no sidecar.
    #[test]
    fn the_played_plr_hydrates_the_stored_loadouts_and_index() {
        let dir = crate::test_world_helpers::test_scratch("plr-loadouts");
        std::fs::create_dir_all(&dir).unwrap();
        let plr = dir.join("Loadout.plr");
        let mut file = crate::player_file::PlayerFileWrite {
            name: "Loadout".into(),
            ..Default::default()
        };
        file.current_loadout = 2;
        file.loadouts[2].armor[3] = (908, 1, 65, true); // Lava Waders, warding, shared
        file.loadouts[2].dye[0] = (1007, 1, 0, false);
        file.loadouts[2].hide[4] = true;
        file.loadouts[0].armor[0] = (89, 1, 0, false);
        crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");

        let mut world = World::new("plr".into(), 200, 300);
        world.world_surface = 200.0;
        world.rock_layer = 240.0;
        world.seed = 42;
        world.compute_column_surface();
        let app = App::new(
            settings::Settings::default(),
            world,
            WorldSections::native(save::WorldSide::default()),
            dir.join("Loadout.trwld"),
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            Some(plr.clone()),
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        let p = app.player.as_ref().expect("the player spawns");
        assert_eq!(p.current_loadout_index, 2, "CurrentLoadoutIndex (`:56447`)");
        let l = &p.loadouts[2];
        assert_eq!(l.armor[3].kind, 908);
        assert_eq!(l.armor[3].count, 1);
        assert_eq!(l.armor[3].prefix, 65);
        assert!(l.is_shared(3), "the slot's favorited bit rides the share word");
        assert_eq!(l.dye[0].kind, 1007);
        assert!(l.hide[4]);
        assert_eq!(p.loadouts[0].armor[0].kind, 89);
        assert_eq!(p.loadouts[1], crate::loadout::EquipmentLoadout::default());
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a13-217 — the sidecar's `statMana` token is restored for a file-less
    /// session, clamped to the effective max (`persist.rs:939-945`,
    /// `Player.cs:55949`, `:55955-55958`).
    #[test]
    fn the_sidecar_mana_token_restores_the_live_pool() {
        let dir = crate::test_world_helpers::test_scratch("sidecar-mana");
        let world_path = dir.join("Mana.trwld");
        let mut world = World::new("mana".into(), 200, 300);
        world.world_surface = 200.0;
        world.rock_layer = 240.0;
        world.seed = 42;
        world.compute_column_surface();
        let mut p = crate::player::Player::spawn(&world);
        p.mana_max_base = 60;
        p.mana_max = 80;
        p.mana = 150; // token 4, above the effective max -> expects the clamp
        p.hp = 55;
        crate::persist::save(
            &world_path,
            &p,
            [(0, 0); 50],
            0,
            [0; 3],
            &[0; 10],
            &[],
            0,
        )
        .expect("the sidecar writes");
        let app = App::new(
            settings::Settings::default(),
            world,
            WorldSections::native(save::WorldSide::default()),
            world_path,
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        let live = app.player.as_ref().expect("the player spawns");
        assert_eq!(live.mana_max_base, 60);
        assert_eq!(live.mana_max, 80);
        assert_eq!(live.mana, 80, "statMana restored and clamped to mana_max");
        assert_eq!(live.hp, 55);
        assert_eq!(
            app.buff_alpha,
            [0.0; crate::buffs::MAX_BUFFS],
            "Main.cs:1008: buffAlpha = new float[BuffID.Count] boots zeroed"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0377 (`Player.cs:55549-55552`): a file-less session restores the
    /// v14 sidecar's inventory prefix and favorite bit (`App.inventory[i].prefix`
    /// and `App.favorite_slots`), not just the `(kind, count)` mirror.
    #[test]
    fn a09_0377_sidecar_restores_inventory_prefix_and_favorite() {
        let dir = crate::test_world_helpers::test_scratch("sidecar-a09-0377");
        let world_path = dir.join("Inv.trwld");
        let mut world = World::new("inv".into(), 200, 300);
        world.world_surface = 200.0;
        world.rock_layer = 240.0;
        world.seed = 42;
        world.compute_column_surface();
        let p = crate::player::Player::spawn(&world);
        let (kind, prefix) = {
            let kind = (1u16..5000)
                .find(|&k| {
                    crate::prefix::rollable_prefixes(k)
                        == Some(crate::prefix::PREFIXES_FOR_ACCESSORIES)
                })
                .expect("a prefixable accessory kind");
            (kind, crate::prefix::PREFIXES_FOR_ACCESSORIES[3])
        };
        let mut slots = [crate::persist::InvSlotSave::default(); 50];
        slots[0] = crate::persist::InvSlotSave {
            kind,
            count: 1,
            prefix,
            favorited: true,
        };
        slots[1] = crate::persist::InvSlotSave {
            kind: 2,
            count: 7,
            prefix: 0,
            favorited: false,
        };
        crate::persist::save_with_inventory(
            &world_path,
            &p,
            &slots,
            0,
            [0; 3],
            &[0; 10],
            &[],
            0,
        )
        .expect("the sidecar writes");
        let app = App::new(
            settings::Settings::default(),
            world,
            WorldSections::native(save::WorldSide::default()),
            world_path,
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        assert_eq!(app.inventory[0].kind, kind);
        assert_eq!(app.inventory[0].count, 1);
        assert_eq!(
            app.inventory[0].prefix, prefix,
            "the reforged prefix is restored"
        );
        assert_eq!(app.inventory[1].kind, 2);
        assert_eq!(app.inventory[1].count, 7);
        assert_eq!(app.inventory[1].prefix, 0);
        assert!(
            app.favorite_slots.contains(&0),
            "the favorite bit is restored"
        );
        assert!(!app.favorite_slots.contains(&1));
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// a02-032 — `NewCraftingUI.Visible` boots false (`NewCraftingUI.cs:240`);
    /// the panel opens only from the toggle/station/guide paths, not from
    /// `Player.OpenInventory` (`Player.cs:5074-5084`).
    #[test]
    fn the_crafting_panel_boots_closed() {
        assert!(!boot_crafting_open(false, false, false), "default boot is closed");
        assert!(!boot_crafting_open(true, true, false), "an open chest closes it");
        assert!(!boot_crafting_open(false, true, true), "TR_NOCRAFT masks TR_CRAFT");
        assert!(boot_crafting_open(false, true, false), "TR_CRAFT opens it");
    }

    /// BUG-21 end to end: the select-world Play enters the world (the lobby does
    /// not come back) and the second swap reuses the cached atlas/font halves
    /// instead of re-decoding them.
    ///
    /// The real `App::new` + `swap_world` path, headless (no window/GPU): the
    /// first swap pays the boot decode, the second must be markedly cheaper and
    /// leave the same atlas.
    #[test]
    fn bug21_swap_world_enters_the_world_and_reuses_the_caches() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some(content) = find_content_dir() else {
            eprintln!("no assets/Content junction: skipping the swap e2e");
            return;
        };
        assets::set_content_dir(content.clone());
        let assets_dir = content.join("Images");

        // Two scratch worlds through the real save path.
        let dir = std::env::temp_dir().join(format!("tr-bug21-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut paths = Vec::new();
        for name in ["Alpha", "Beta"] {
            let path = dir.join(format!("{name}.trwld"));
            let mut w = World::new(name.into(), 64, 64);
            w.compute_column_surface();
            save::save(&path, &w, &save::WorldSide::default()).unwrap();
            paths.push(path);
        }

        // The boot App over the first world, with the boot caches filled exactly
        // like `main` does.
        let (mut world, sections) = load_world(&paths[0]).unwrap();
        let mut boot_static = None;
        let mut boot_fonts = None;
        let (atlas, font_atlas, lookups, stats) =
            build_atlas_reusing_static(&mut world, &assets_dir, &mut boot_static, &mut boot_fonts)
                .expect("boot atlas");
        let mut app = App::new(
            settings::Settings::default(),
            world,
            sections,
            paths[0].clone(),
            atlas,
            font_atlas,
            lookups,
            stats,
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        app.static_sheets = boot_static;
        app.fonts_cache = boot_fonts;
        // The boot default: the legacy menu is open (the lobby).
        assert!(app.menu.is_some(), "the boot App opens the lobby");

        // The Play: the world swaps in and the lobby must not come back.
        // W4-g24 — `playWorldCallBack`'s tail (`WorldGen.cs:6789`): the
        // world-enter plays the Menu_Close (11) exactly once per swap.
        let plays_before = app.audio.played_count();
        app.swap_world(&paths[1]).expect("first swap");
        assert_eq!(
            app.audio.played_count(),
            plays_before + 1,
            "the world-enter cue (case 11, draw-free)"
        );
        assert!(app.menu.is_none(), "the lobby must not come back");
        assert!(app.front.is_none(), "the 888 side clears too");
        assert_eq!(app.world.name, "Beta", "the selected world is live");
        assert!(app.static_sheets.is_some(), "the static half is cached");
        assert!(app.fonts_cache.is_some(), "the font tables are cached");
        assert!(
            app.font_atlas.is_some(),
            "the font page texture rides the swap"
        );

        // The second Play reuses both caches (the decode half is pinned by
        // `assets::tests::test_the_second_atlas_build_reuses_the_static_half`,
        // which measures the atlas build alone; a wall-clock assertion here
        // would flake on the rest of `App::new`).
        app.swap_world(&paths[0]).expect("second swap");
        assert_eq!(app.world.name, "Alpha");
        assert!(app.menu.is_none() && app.front.is_none());
        assert!(app.static_sheets.is_some() && app.fonts_cache.is_some());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// W4-c24 seal — `Main.ActivePlayerFileData` survives `Main.LoadWorld`
    /// (`Main.SelectPlayer`'s `data.SetAsActive()`, `Main.cs:68049-68057` →
    /// `IO/PlayerFileData.cs:62-66`; `LoadWorld` itself never touches it): the CharPlay-hydrated per-character Journey
    /// state (the research counts, the three per-player powers, the
    /// spawn-rate cache, the session difficulty + name) rides `swap_world`'s
    /// `App::new` reset; the per-WORLD powers come from the new world's
    /// section, not the old App. WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_c24_the_character_journey_state_rides_the_world_swap() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some(content) = find_content_dir() else {
            eprintln!("no assets/Content junction: skipping the swap carry");
            return;
        };
        assets::set_content_dir(content.clone());
        let dir = std::env::temp_dir().join(format!("tr-c24-carry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut paths = Vec::new();
        for name in ["Alpha", "Beta"] {
            let path = dir.join(format!("{name}.trwld"));
            let mut w = World::new(name.into(), 64, 64);
            w.compute_column_surface();
            save::save(&path, &w, &save::WorldSide::default()).unwrap();
            paths.push(path);
        }
        let (mut world, sections) = load_world(&paths[0]).unwrap();
        let (atlas, font_atlas, lookups, stats) = build_atlas_reusing_static(
            &mut world,
            &content.join("Images"),
            &mut None,
            &mut None,
        )
        .expect("boot atlas");
        let mut app = App::new(
            settings::Settings::default(),
            world,
            sections,
            paths[0].clone(),
            atlas,
            font_atlas,
            lookups,
            stats,
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        // The CharPlay hydration's landed state (app/flow.rs's read arm).
        app.research.register_sacrifice(8, 100); // Torch, fully
        app.research.register_sacrifice(2, 37); // Dirt, partial
        app.session_draft = Some(ui::char_creation::NewPlayerDraft {
            name: "Hydra".into(),
            difficulty: 3,
            ..Default::default()
        });
        app.player_name = "Hydra".into();
        app.creative_powers.set(
            crate::creative::PowerId::Godmode,
            crate::creative::PowerState::Toggle(true),
        );
        app.creative_powers.set(
            crate::creative::PowerId::FarPlacementRange,
            crate::creative::PowerState::Toggle(true),
        );
        app.creative_powers.set(
            crate::creative::PowerId::SpawnRate,
            crate::creative::PowerState::Slider(0.75),
        );
        app.journey.spawn_rate_cache = 0.75;
        // The old world's per-world FreezeTime ON — the new world's section
        // carries none, so the swap must NOT carry it across.
        app.creative_powers.set(
            crate::creative::PowerId::FreezeTime,
            crate::creative::PowerState::Toggle(true),
        );
        app.swap_world(&paths[1]).expect("the swap");
        // The per-character halves survived (`ActivePlayerFileData`).
        assert_eq!(app.research.sacrificed(8), 100);
        assert_eq!(app.research.sacrificed(2), 37);
        assert!(app.research.is_fully_researched(8));
        assert_eq!(app.active_player_difficulty(), 3);
        assert_eq!(app.player_name, "Hydra");
        assert!(app.creative_powers.god_mode());
        assert!(app.creative_powers.far_placement_range());
        assert!((app.creative_powers.slider(crate::creative::PowerId::SpawnRate) - 0.75).abs() < 1e-6);
        assert!((app.journey.spawn_rate_cache - 0.75).abs() < 1e-6);
        // The per-world power re-loaded from the new world (off), not carried.
        assert!(!app.creative_powers.toggle(crate::creative::PowerId::FreezeTime));
        // The world-enter forced research check ran on the carried tracker
        // (Player.cs:321) — a 2-row tracker stays far from the half threshold.
        assert!(
            !app.achievements.list.iter().any(|a| a.name == "TRASH_COMPACTOR" && a.completed),
            "the carried tracker is far from half the catalog"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A09-0009 — `swap_world` carries the play-time base only while the SAME
    /// character stays active (`Main.ActivePlayerFileData` survives
    /// `LoadWorld`, `Main.cs:68049-68057`); a cold boot (base 0) or a switch
    /// to another card keeps the freshly loaded `.plr`'s own `playTime`
    /// (`Player.cs:55874-55881`).
    #[test]
    fn a09_0009_swap_world_keeps_each_characters_play_time() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some(content) = find_content_dir() else {
            eprintln!("no assets/Content junction: skipping the play-time swap test");
            return;
        };
        assets::set_content_dir(content.clone());
        let dir = crate::test_world_helpers::test_scratch("a09-0009-playtime");
        let mut paths = Vec::new();
        for name in ["Alpha", "Beta"] {
            let path = dir.join(format!("{name}.trwld"));
            let mut w = World::new(name.into(), 64, 64);
            w.compute_column_surface();
            save::save(&path, &w, &save::WorldSide::default()).unwrap();
            paths.push(path);
        }
        let make_plr = |name: &str, ticks: i64| {
            let plr = dir.join(format!("{name}.plr"));
            let file = crate::player_file::PlayerFileWrite {
                name: name.into(),
                play_time_ticks: ticks,
                ..Default::default()
            };
            crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");
            plr
        };
        let a = make_plr("Astra", 111_111);
        let b = make_plr("Borealis", 222_222);

        let (mut world, sections) = load_world(&paths[0]).unwrap();
        let (atlas, font_atlas, lookups, stats) = build_atlas_reusing_static(
            &mut world,
            &content.join("Images"),
            &mut None,
            &mut None,
        )
        .expect("boot atlas");
        let mut app = App::new(
            settings::Settings::default(),
            world,
            sections,
            paths[0].clone(),
            atlas,
            font_atlas,
            lookups,
            stats,
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        assert_eq!(app.play_time_base_ticks, 0, "boot has no character");
        assert!(app.loaded_player_path.is_none());

        // Cold boot -> pick character A -> Play: the menu App's base is 0; the
        // swap must keep A's own `.plr` playTime (not overwrite it with 0).
        app.play_player = Some(a.clone());
        app.session_draft = None;
        app.swap_world(&paths[1]).expect("first swap");
        assert_eq!(app.loaded_player_path.as_deref(), Some(a.as_path()));
        assert_eq!(
            app.play_time_base_ticks, 111_111,
            "the fresh App's loaded A playTime wins over the menu App's 0 base"
        );

        // Same character -> another world keeps the accumulated session time.
        app.play_time_started = None;
        app.play_time_base_ticks += 500;
        app.swap_world(&paths[0]).expect("same-character swap");
        assert_eq!(app.play_time_base_ticks, 111_611, "same card keeps its base");

        // Switch to character B (owner A != play_player B): B's `.plr` value
        // must replace A's accumulated ticks.
        app.play_player = Some(b.clone());
        app.swap_world(&paths[0]).expect("character switch swap");
        assert_eq!(app.loaded_player_path.as_deref(), Some(b.as_path()));
        assert_eq!(
            app.play_time_base_ticks, 222_222,
            "character B does not inherit A's play time"
        );

        // After CharPlay's hydration of B (`apply_loaded_character`), a
        // same-card swap carries B's base, not a stale value.
        app.apply_loaded_character(&crate::player_file::read_player_file(&b).unwrap());
        app.play_time_started = None;
        app.swap_world(&paths[1]).expect("B swap");
        assert_eq!(app.play_time_base_ticks, 222_222);
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0010 — a `.plr`-loaded Journey character keeps difficulty 3 after
    /// `swap_world` (`Main.ActivePlayerFileData.Player.difficulty` survives
    /// `LoadWorld`, `Main.cs:68049-68057`; `CreativeUI.cs:98-116`): the fresh
    /// App's empty `players` list / cleared `session_draft` must not answer 0.
    #[test]
    fn a09_0010_swap_world_keeps_loaded_journey_difficulty() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some(content) = find_content_dir() else {
            eprintln!("no assets/Content junction: skipping the difficulty swap test");
            return;
        };
        assets::set_content_dir(content.clone());
        let dir = crate::test_world_helpers::test_scratch("a09-0010-journey-diff");
        let mut paths = Vec::new();
        for name in ["Alpha", "Beta"] {
            let path = dir.join(format!("{name}.trwld"));
            let mut w = World::new(name.into(), 64, 64);
            w.compute_column_surface();
            save::save(&path, &w, &save::WorldSide::default()).unwrap();
            paths.push(path);
        }
        let write_card = |name: &str, difficulty: u8| {
            let plr = dir.join(format!("{name}.plr"));
            let file = crate::player_file::PlayerFileWrite {
                name: name.into(),
                difficulty,
                ..Default::default()
            };
            crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");
            plr
        };
        let journey = write_card("Hydra", 3);
        let classic = write_card("Moss", 0);

        let (mut world, sections) = load_world(&paths[0]).unwrap();
        let (atlas, font_atlas, lookups, stats) = build_atlas_reusing_static(
            &mut world,
            &content.join("Images"),
            &mut None,
            &mut None,
        )
        .expect("boot atlas");
        let mut app = App::new(
            settings::Settings::default(),
            world,
            sections,
            paths[0].clone(),
            atlas,
            font_atlas,
            lookups,
            stats,
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        // CharPlay on the saved Journey card: hydrate the live body, then the
        // WorldSelect/WorldPlay state (no session draft).
        app.play_player = Some(journey.clone());
        app.apply_loaded_character(&crate::player_file::read_player_file(&journey).unwrap());
        app.session_draft = None;
        app.players.clear();
        app.swap_world(&paths[1]).expect("swap");
        assert!(app.players.is_empty(), "the fresh App has no card list");
        assert!(app.session_draft.is_none(), "a saved card has no draft");
        assert_eq!(
            app.player.as_ref().expect("body").difficulty,
            3,
            "the live body hydrated from the Journey .plr"
        );
        assert_eq!(
            app.active_player_difficulty(),
            3,
            "journey difficulty survives the swap"
        );
        app.journey.enabled = true;
        assert!(
            app.journey_available(),
            "CreativeUI gate is open for the Journey card"
        );

        // A Classic card must stay 0 (no stale Journey state leaks over).
        app.play_player = Some(classic.clone());
        app.apply_loaded_character(&crate::player_file::read_player_file(&classic).unwrap());
        app.swap_world(&paths[0]).expect("classic swap");
        assert_eq!(app.active_player_difficulty(), 0);
        assert!(!app.journey_available());

        // The two draw gates read the live helper's snapshot, not session_draft.
        let draw_src = include_str!("frame/draw.rs");
        assert!(
            !draw_src.contains("session_draft.as_ref().map_or(0, |d| d.difficulty)"),
            "CreativeUI draw gates must use active_player_difficulty"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0011 — the `.plr` `FindSpawn` bed row for this world must place the
    /// spawned body at the bed (`CheckSpawn` → `Spawn_SetPosition`,
    /// `Player.cs:37918-37923`, `:37969-37973`, `:55315-55332`), not at the
    /// world spawn computed before the row was read.
    #[test]
    fn a09_0011_plr_bed_spawn_places_the_spawned_player() {
        let dir = crate::test_world_helpers::test_scratch("a09-0011-bedspawn");
        std::fs::create_dir_all(&dir).unwrap();
        let build_world = || {
            let mut world = World::new("Bedland".into(), 200, 200);
            world.world_id = 4242;
            world.world_surface = 100.0;
            world.rock_layer = 120.0;
            world.seed = 42;
            crate::test_world_helpers::build_furnished_room(&mut world, 60, 100, 12, 9);
            let bed = world.index(67, 107);
            world.tiles[bed] = Tile {
                kind: 79,
                frame_x: 0,
                frame_y: 0,
                ..Default::default()
            };
            world.tiles[bed].flags |= FLAG_ACTIVE;
            world.spawn_x = 100;
            world.spawn_y = 120;
            world.compute_column_surface();
            world.compute_chunks();
            assert!(
                crate::world_sim::editing::bed_spawn_valid(&world, 67, 108).is_ok(),
                "the furnished-room bed must validate through CheckSpawn"
            );
            assert!(world.bed_spawn.is_none(), "a native world carries no bed_spawn");
            world
        };
        let world = build_world();
        let plr = dir.join("Sleeper.plr");
        let file = crate::player_file::PlayerFileWrite {
            name: "Sleeper".into(),
            spawn_points: vec![(67, 108, world.world_id, world.name.clone())],
            ..Default::default()
        };
        crate::player_file::write_player_file(&plr, &file).expect("the .plr writes");
        let mut app = App::new(
            settings::Settings::default(),
            world,
            WorldSections::native(save::WorldSide::default()),
            dir.join("Bedland.trwld"),
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            Some(plr.clone()),
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        assert_eq!(
            app.world.bed_spawn,
            Some((67, 108)),
            "the .plr row seeds world.bed_spawn"
        );
        let p = app.player.as_mut().expect("the player spawns");
        assert_eq!(p.x, 67.0 * TILE_PX + 8.0 - p.width * 0.5, "bed spawn X");
        assert_eq!(p.y, 108.0 * TILE_PX - p.height, "bed spawn feet");
        assert_eq!((p.prev_x, p.prev_y), (p.x, p.y), "position snapshot follows");
        assert!(
            p.take_force_clear().is_none(),
            "the world-spawn fallback's queued area clear is dropped on the bed landing"
        );

        // A spawn row for another world leaves the body on the world spawn.
        let other = dir.join("Other.plr");
        let file = crate::player_file::PlayerFileWrite {
            name: "Other".into(),
            spawn_points: vec![(67, 108, 999_999, "Elsewhere".into())],
            ..Default::default()
        };
        crate::player_file::write_player_file(&other, &file).expect("the .plr writes");
        let app = App::new(
            settings::Settings::default(),
            build_world(),
            WorldSections::native(save::WorldSide::default()),
            dir.join("Bedland.trwld"),
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            Some(other.clone()),
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        assert_eq!(app.world.bed_spawn, None, "no matching row -> no bed spawn");
        let p = app.player.as_ref().expect("the player spawns");
        assert_ne!(
            (p.x, p.y),
            (
                67.0 * TILE_PX + 8.0 - p.width * 0.5,
                108.0 * TILE_PX - p.height
            ),
            "an unrelated world's row must not move the player to the bed"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0073 — `Player.FindSpawn` (`Player.cs:55315-55332`): the loaded
    /// character's own `.plr` spawn rows are the only bed-spawn source. A world
    /// loaded with a stale world-side `World::bed_spawn` (the `.trwld` v5 tail
    /// of another character) must be replaced by the `.plr` row — or cleared
    /// (`SpawnX = -1`) when the character has no row for this world.
    #[test]
    fn a09_0073_world_bed_spawn_never_overrides_the_plr_row() {
        let dir = crate::test_world_helpers::test_scratch("a09-0073-bedover");
        std::fs::create_dir_all(&dir).unwrap();
        let build_world = |bed_spawn: Option<(i32, i32)>| {
            let mut world = World::new("Bedland".into(), 200, 200);
            world.world_id = 4242;
            world.world_surface = 100.0;
            world.rock_layer = 120.0;
            world.seed = 42;
            crate::test_world_helpers::build_furnished_room(&mut world, 60, 100, 12, 9);
            let bed = world.index(67, 107);
            world.tiles[bed] = Tile {
                kind: 79,
                frame_x: 0,
                frame_y: 0,
                ..Default::default()
            };
            world.tiles[bed].flags |= FLAG_ACTIVE;
            world.spawn_x = 100;
            world.spawn_y = 120;
            world.bed_spawn = bed_spawn;
            world.compute_column_surface();
            world.compute_chunks();
            world
        };
        let open = |world: World, plr: std::path::PathBuf| {
            App::new(
                settings::Settings::default(),
                world,
                WorldSections::native(save::WorldSide::default()),
                dir.join("Bedland.trwld"),
                tr_render::Atlas::build(Vec::new(), 8192),
                None,
                assets::Lookups::default(),
                (0, 0, 0, 0),
                Some(plr),
                audio::Audio::default(),
                audio::MusicSystem::default(),
            )
        };
        // A different character (no row for Bedland) must not inherit the world's
        // stale bed spawn saved by someone else.
        let other = dir.join("Other.plr");
        crate::player_file::write_player_file(
            &other,
            &crate::player_file::PlayerFileWrite {
                name: "Other".into(),
                spawn_points: vec![(67, 108, 999_999, "Elsewhere".into())],
                ..Default::default()
            },
        )
        .expect("the .plr writes");
        let app = open(build_world(Some((67, 108))), other);
        assert_eq!(
            app.world.bed_spawn, None,
            "a character without a Bedland row clears the stale world-side bed"
        );
        let p = app.player.as_ref().expect("the player spawns");
        assert_ne!(
            (p.x, p.y),
            (
                67.0 * TILE_PX + 8.0 - p.width * 0.5,
                108.0 * TILE_PX - p.height
            ),
            "the unrelated character does not land on the stored bed"
        );
        // The character's own row always wins over a stale world-side cell.
        let sleeper = dir.join("Sleeper.plr");
        crate::player_file::write_player_file(
            &sleeper,
            &crate::player_file::PlayerFileWrite {
                name: "Sleeper".into(),
                spawn_points: vec![(67, 108, 4242, "Bedland".into())],
                ..Default::default()
            },
        )
        .expect("the .plr writes");
        let app = open(build_world(Some((50, 102))), sleeper);
        assert_eq!(
            app.world.bed_spawn,
            Some((67, 108)),
            "the .plr row overrides the stale world-side bed"
        );
        // A failed read leaves a fresh character with no spawn rows.
        let app = open(build_world(Some((67, 108))), dir.join("Missing.plr"));
        assert_eq!(
            app.world.bed_spawn, None,
            "a failed character read inherits no world-side bed"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// A09-0077 — `Player.cs:37889-37894` (`Main.netMode == 0`): a Host & Play
    /// load (`start_hosting` → `swap_world` with `menu_server`) must not
    /// register the single-player TorchGod bestiary kill (nor keep the angler
    /// single-player collapse); a plain single-player swap still does both.
    #[test]
    fn a09_0077_host_and_play_swap_skips_single_player_derivations() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some(content) = find_content_dir() else {
            eprintln!("no assets/Content junction: skipping the A09-0077 host-swap check");
            return;
        };
        assets::set_content_dir(content.clone());
        let dir = std::env::temp_dir().join(format!("tr-a09-0077-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let plr = dir.join("Torch.plr");
        crate::player_file::write_player_file(
            &plr,
            &crate::player_file::PlayerFileWrite {
                name: "Torch".into(),
                unlocked_biome_torches: true,
                ..Default::default()
            },
        )
        .expect("the .plr writes");
        let mut paths = Vec::new();
        for name in ["Alpha", "Beta"] {
            let path = dir.join(format!("{name}.trwld"));
            let mut w = World::new(name.into(), 64, 64);
            w.compute_column_surface();
            if name == "Beta" {
                w.angler_who_finished_today = vec!["Torch".into()];
            }
            save::save(&path, &w, &save::WorldSide::default()).unwrap();
            paths.push(path);
        }
        let (mut world, sections) = load_world(&paths[0]).unwrap();
        let (atlas, font_atlas, lookups, stats) = build_atlas_reusing_static(
            &mut world,
            &content.join("Images"),
            &mut None,
            &mut None,
        )
        .expect("boot atlas");
        let mut app = App::new(
            settings::Settings::default(),
            world,
            sections,
            paths[0].clone(),
            atlas,
            font_atlas,
            lookups,
            stats,
            Some(plr.clone()),
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        // Host & Play: the parked world swaps under the menu_server intent, then
        // `start_hosting` assigns the Host role.
        app.menu_server = true;
        app.host_pending = true;
        app.host_world = Some(paths[1].clone());
        app.start_hosting(0, String::new());
        assert!(matches!(app.net, NetRole::Host(_)), "the host role is live");
        assert_eq!(app.world.name, "Beta");
        assert!(
            app.player.as_ref().is_some_and(|p| p.unlocked_biome_torches),
            "precondition: the character has unlockedBiomeTorches"
        );
        assert_eq!(
            app.bestiary.kills.get_kill_count("TorchGod"),
            0,
            "Host & Play (netMode != 0) must not register the TorchGod kill"
        );
        assert!(
            !app.world.angler_quest_finished && !app.world.angler_quest_turned_in,
            "Host & Play must not collapse the single-player angler hand-in"
        );
        // Back to single player: the same world load runs the netMode == 0 arms.
        app.net = NetRole::Off;
        app.menu_server = false;
        app.swap_world(&paths[1]).expect("single-player swap");
        assert_eq!(
            app.bestiary.kills.get_kill_count("TorchGod"),
            1,
            "single-player world entry registers the TorchGod kill"
        );
        assert!(
            app.world.angler_quest_finished && app.world.angler_quest_turned_in,
            "single-player derives today's angler hand-in from the world list"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// BUG-05/07: the no-world front end. The production boot is the empty
    /// sentinel path: vanilla boots to the main menu and loads no world until
    /// the player presses Play (`UIWorldListItem.PlayGame`, `:361-377` →
    /// `WorldFile.LoadWorld`, `WorldFile.cs:647`); `Main.ActiveWorldFileData`
    /// is constructed non-null at static init (`Main.cs:1991`), so the
    /// no-world state is the menu, not a null field. `load_world` turns the
    /// sentinel into the all-air backdrop world without reading or writing
    /// any file. The sentinel uses the C# title-screen static defaults
    /// (`Main.cs:1088-1096`: 8401x2401).
    #[test]
    fn the_front_end_boot_has_no_world_and_no_generated_save() {
        assert_eq!(front_end_world_path(), PathBuf::new());
        assert!(is_front_end_world_path(Path::new("")));
        assert!(!is_front_end_world_path(Path::new("Worlds/Somewhere.trwld")));
        let (world, sections) = load_world(&front_end_world_path()).unwrap();
        assert_eq!((world.width, world.height), (8401, 2401));
        assert!(world.tiles.iter().all(|t| !t.active()), "all-air backdrop");
        assert!(world.column_surface.iter().all(|&s| s == world.height));
        assert!(sections.native.chests.is_empty());
    }

    /// c2352/c2353: a v >= 18 `.trwld` stores its GUID verbatim (`save.rs`
    /// v18 identity head) — a stored Guid.Empty must NOT be re-rolled at load;
    /// only a pre-v18 `.trwld` (no identity block) reads as absent.
    #[test]
    fn a_stored_zero_guid_in_a_native_save_is_not_rerolled() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = crate::test_world_helpers::test_scratch("zero-guid");
        let path = dir.join("tr-zero-guid.trwld");
        let mut w = World::new("zero-guid".into(), 32, 32);
        w.unique_id = [0u8; 16];
        save::save(&path, &w, &save::WorldSide::default()).unwrap();
        let (loaded, sections) = load_world(&path).expect("scratch world loads");
        crate::test_world_helpers::remove_scratch(&dir);
        assert!(sections.native_version >= 18, "the current writer is v18+");
        assert_eq!(loaded.unique_id, [0u8; 16], "a stored Guid.Empty is kept");
    }

    /// A09-0257 / `WorldFile.cs:729-739`: a pre-v18 native `.trwld` carries no
    /// CreationTime field (parses 0), so `load_world` stamps the file's OS
    /// creation time like the pre-141 `.wld` fallback; a v18+ file keeps its
    /// stored value, zero included.
    #[test]
    fn a09_0257_pre_v18_native_load_stamps_file_creation_time() {
        let _env = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = crate::test_world_helpers::test_scratch("a09-0257-created");
        let path = dir.join("pre-v18.trwld");
        let mut w = World::new("pre-v18".into(), 32, 32);
        w.creation_time = 1;
        let mut bytes = save::to_bytes(&w, &save::WorldSide::default()).unwrap();
        crate::test_world_helpers::downgrade_trwld_to(&mut bytes, 17);
        std::fs::write(&path, &bytes).unwrap();
        let created = tr_core::clock::file_created_binary(&path)
            .expect("scratch file exposes a creation time");
        let (loaded, sections) = load_world(&path).expect("pre-v18 native world loads");
        assert!(sections.native_version < 18, "the fixture is pre-v18");
        assert_eq!(
            loaded.creation_time, created,
            "a pre-v18 native load stamps the OS creation time"
        );
        let zero_path = dir.join("v18-zero.trwld");
        save::save(
            &zero_path,
            &World::new("zero".into(), 32, 32),
            &save::WorldSide::default(),
        )
        .unwrap();
        let (zloaded, zsections) = load_world(&zero_path).expect("v18 native world loads");
        crate::test_world_helpers::remove_scratch(&dir);
        assert!(zsections.native_version >= 18, "the second fixture is v18+");
        assert_eq!(zloaded.creation_time, 0, "a v18+ stored zero is kept");
    }

    /// A09-0256 / `WorldFile.cs:749-780`: `isGeneratingOrLoadingWorld` (the
    /// crash context) is raised only around the load-time liquid settle in
    /// `App::new`, not during `load_world`'s file parse/framing.
    #[test]
    fn a09_0256_load_crash_context_wraps_the_settle_only() {
        let src = include_str!("mod.rs");
        let lw_start = src.find("pub(crate) fn load_world(").expect("load_world");
        let lw_end = lw_start
            + src[lw_start..]
                .find("\nfn tr_rect(")
                .expect("the function after load_world");
        let lw = &src[lw_start..lw_end];
        assert!(
            !lw.contains("set_world_gen_crash_context"),
            "load_world must not publish the crash context during parse/framing"
        );
        assert!(
            !lw.contains("WorldGenCrashContextGuard"),
            "load_world must not hold the crash-context guard"
        );
        let app_new = src.find("    pub(crate) fn new(").expect("App::new");
        let settle = app_new
            + src[app_new..]
                .find("settle_loaded_world(")
                .expect("the load settle call");
        let gate = app_new
            + src[app_new..settle]
                .rfind("if !crate::env::no_settle() && !staging {")
                .expect("the settle gate");
        let set = gate
            + src[gate..settle]
                .find("set_world_gen_crash_context(Some(crate::WorldGenCrashContext {")
                .expect("context published inside the settle block");
        let guard = gate
            + src[gate..settle]
                .find("let _load_crash_ctx = crate::WorldGenCrashContextGuard;")
                .expect("guard held inside the settle block");
        assert!(set < guard, "context is published before the guard is armed");
        assert!(guard < settle, "the guard is armed before settle_loaded_world");
    }

    /// The core `edit.rs` doorway fixture: stone floor y = 20, ceiling y = 16
    /// (a 3-tall opening at rows 17..=19), deep enough inside the world for
    /// `CanPlace`'s 5-tile edge margin (`TileObject.cs:215`).
    fn doorway_world() -> World {
        let mut w = World::new("t".into(), 40, 40);
        w.frame_important = vec![false; td::TILE_COUNT];
        for x in 0..40 {
            for y in [16, 20] {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    #[test]
    fn tr_place_parsing_defaults_and_groups() {
        // `[x, y, kind]` groups default to style 0 / dir 1 (Decisions #6/#7);
        // 4- and 5-number groups override style and style+dir.
        let ops = with_pin("TR_PLACE", "10,19,18;14,19,21,0,-1", || {
            crate::env::place_ops()
        });
        assert_eq!(ops.len(), 2);
        assert_eq!(
            (ops[0].x, ops[0].y, ops[0].kind, ops[0].style, ops[0].dir),
            (10, 19, 18, 0, 1)
        );
        assert_eq!(
            (ops[1].x, ops[1].y, ops[1].kind, ops[1].style, ops[1].dir),
            (14, 19, 21, 0, -1)
        );
        // Malformed groups are dropped; well-formed ones survive.
        assert_eq!(
            with_pin("TR_PLACE", "x,y,18;5,19,4", || crate::env::place_ops()).len(),
            1
        );
        assert!(with_pin("TR_PLACE", "", || crate::env::place_ops()).is_empty());
    }

    #[test]
    fn tr_toggle_parsing_default_count() {
        let ops = with_pin("TR_TOGGLE", "2026,198;7,9,3", || crate::env::toggle_ops());
        assert_eq!(ops.len(), 2);
        assert_eq!((ops[0].x, ops[0].y, ops[0].n), (2026, 198, 1));
        assert_eq!((ops[1].x, ops[1].y, ops[1].n), (7, 9, 3));
        // Wrong arity is dropped; a negative count clamps to 0 presses.
        assert!(with_pin("TR_TOGGLE", "1,2,3,4", || crate::env::toggle_ops()).is_empty());
        assert_eq!(
            with_pin("TR_TOGGLE", "1,2,-5", || crate::env::toggle_ops())[0].n,
            0
        );
    }

    #[test]
    fn tr_hook_chain_places_and_toggles_a_door() {
        // TR_FILL floor+ceiling -> TR_PLACE door -> TR_TOGGLE x2: the whole
        // hook chain on a synthetic world, ending closed with the closed
        // frames restored — the screenshot scenario in miniature.
        let mut w = World::new("t".into(), 40, 40);
        apply_tr_fill(&mut w, "0,20,40,1,1");
        apply_tr_fill(&mut w, "0,16,40,1,1");
        assert!(w.tile(10, 20).unwrap().active(), "fill wrote the floor");
        apply_tr_places(
            &mut w,
            &with_pin("TR_PLACE", "10,19,10", crate::env::place_ops),
        );
        assert!(w.tile(10, 19).unwrap().active() && w.tile(10, 17).unwrap().active());
        // `place` guarantees the frame_important bit (Decision #4).
        assert!(w.frame_important[10]);
        let closed_frame = w.tile(10, 18).unwrap().frame_y;
        apply_tr_toggles(
            &mut w,
            &with_pin("TR_TOGGLE", "10,18,1", crate::env::toggle_ops),
        );
        assert!(
            w.tile(10, 18).unwrap().active() && w.tile(10, 18).unwrap().kind == 11,
            "one press opens the door"
        );
        assert!(w.frame_important[11], "open_door keeps the tile-11 bit");
        apply_tr_toggles(
            &mut w,
            &with_pin("TR_TOGGLE", "10,18,1", crate::env::toggle_ops),
        );
        assert_eq!(
            w.tile(10, 18).unwrap().kind,
            10,
            "the second press closes it again"
        );
        assert_eq!(w.tile(10, 18).unwrap().frame_y, closed_frame);
    }

    #[test]
    fn tr_tiles_parsing_kinds_frames_and_clear_groups() {
        // The TR_TILES dev hook parses fixture writes: 5 tokens `x,y,kind,fx,fy`
        // place one tile with explicit frames (negative frames are meaningful —
        // `-1` is "must be computed"), 4 tokens `x,y,w,h` are the clear
        // rectangle carrying the kind −1 sentinel.
        let ops = with_pin("TR_TILES", "5,6,82,0,18;7,8,82,18,-1", || {
            crate::env::tile_ops()
        });
        assert_eq!(ops.len(), 2, "groups split on ';'");
        assert_eq!(
            (
                ops[0].x,
                ops[0].y,
                ops[0].kind,
                ops[0].fx,
                ops[0].fy,
                ops[0].w,
                ops[0].h
            ),
            (5, 6, 82, 0, 18, 1, 1)
        );
        assert_eq!(
            (ops[1].x, ops[1].y, ops[1].kind, ops[1].fx, ops[1].fy),
            (7, 8, 82, 18, -1)
        );
        let clear = with_pin("TR_TILES", "10,10,3,2", crate::env::tile_ops);
        assert_eq!(clear.len(), 1);
        assert_eq!(
            (
                clear[0].x,
                clear[0].y,
                clear[0].w,
                clear[0].h,
                clear[0].kind
            ),
            (10, 10, 3, 2, -1)
        );
        assert_eq!((clear[0].fx, clear[0].fy), (0, 0));
        // Both forms mix freely in one fixture string.
        let mixed = with_pin("TR_TILES", "5,6,82,0,18;0,0,3,2", crate::env::tile_ops);
        assert_eq!(mixed.len(), 2);
        assert_eq!(mixed[0].kind, 82);
        assert_eq!(mixed[1].kind, -1);
    }

    #[test]
    fn tr_tiles_parsing_skips_malformed_groups() {
        // The fixture is one env value; a malformed group must be dropped whole
        // without aborting the well-formed ones around it.
        assert!(
            with_pin("TR_TILES", "", crate::env::tile_ops).is_empty(),
            "the empty string places nothing"
        );
        assert!(
            with_pin("TR_TILES", "1,2", crate::env::tile_ops).is_empty(),
            "2 tokens is not a form"
        );
        assert!(
            with_pin("TR_TILES", "1,2,3", crate::env::tile_ops).is_empty(),
            "3 tokens is not a form"
        );
        assert!(
            with_pin("TR_TILES", "1,2,3,4,5,6", crate::env::tile_ops).is_empty(),
            "6 tokens is not a form"
        );
        assert!(
            with_pin("TR_TILES", "x,y,82,0,18", crate::env::tile_ops).is_empty(),
            "non-numeric coords"
        );
        assert!(
            with_pin("TR_TILES", "1,2,82,0,z", crate::env::tile_ops).is_empty(),
            "non-numeric frames"
        );
        assert_eq!(
            with_pin("TR_TILES", "1,2,3;5,6,82,0,18", crate::env::tile_ops).len(),
            1
        );
    }

    #[test]
    fn tr_tiles_apply_writes_kind_frames_and_marks_frame_important() {
        // The dev harness stages the render scene by direct world writes: the
        // exact kind and frames land at the one cell with FLAG_ACTIVE, the
        // frame_important mark keeps the written frames alive through the
        // post-hook re-frame, and the edit bumps the world revision.
        let mut w = World::new("t".into(), 40, 40);
        w.frame_important = vec![false; td::TILE_COUNT];
        // A lived-in cell: the write form must replace it wholesale (wall drops).
        let i = w.index(5, 6);
        w.tiles[i] = Tile {
            kind: 1,
            wall: 5,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let rev_before = w.revision;
        apply_tr_tiles(
            &mut w,
            &with_pin("TR_TILES", "5,6,82,0,18", crate::env::tile_ops),
        );
        let t = w.tile(5, 6).unwrap();
        assert_eq!(t.kind, 82);
        assert_eq!((t.frame_x, t.frame_y), (0, 18));
        assert!(t.active(), "the fixture cell renders");
        assert_eq!(t.wall, 0, "the write replaces the whole cell");
        assert!(
            w.frame_important[82],
            "the written kind is marked frame-important"
        );
        assert!(!w.frame_important[1], "only the written kind is marked");
        assert!(w.revision > rev_before, "a write bumps the world revision");
        assert!(!w.tile(6, 6).unwrap().active(), "the write stays 1x1");
    }

    #[test]
    fn tr_tiles_apply_clear_resets_cells_to_default() {
        // The clear form wipes the whole rectangle to a blank stage cell —
        // the default Tile: no kind, no wall, nothing active — so the fixture
        // stages a clean scene on lived-in terrain.
        let mut w = World::new("t".into(), 40, 40);
        w.frame_important = vec![false; td::TILE_COUNT];
        for x in 10..13 {
            for y in 10..12 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    wall: 5,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let rev_before = w.revision;
        apply_tr_tiles(
            &mut w,
            &with_pin("TR_TILES", "10,10,3,2", crate::env::tile_ops),
        );
        for x in 10..13 {
            for y in 10..12 {
                assert_eq!(
                    *w.tile(x, y).unwrap(),
                    Tile::default(),
                    "the clear resets {x},{y} to the default cell"
                );
            }
        }
        assert!(w.revision > rev_before, "a clear bumps the world revision");
        assert!(
            !w.tile(9, 10).unwrap().active(),
            "the clear stays inside w*h"
        );
    }

    #[test]
    fn tr_tiles_apply_out_of_bounds_writes_nothing() {
        // Groups that fall outside the world are skipped cell by cell; nothing
        // is touched, so the revision stays exactly where it was.
        let mut w = World::new("t".into(), 40, 40);
        w.frame_important = vec![false; td::TILE_COUNT];
        apply_tr_tiles(
            &mut w,
            &with_pin("TR_TILES", "1000,1000,4,4;-5,-5,4,4", crate::env::tile_ops),
        );
        assert_eq!(w.revision, 0, "nothing touched -> no revision bump");
    }

    #[test]
    fn c2355_tr_rect_and_fill_drop_out_of_range_tokens() {
        // c2355: checked rectangle — tokens must fit i32 and the far edge must
        // not overflow; an out-of-range token drops the whole group instead of
        // wrapping through a narrowing `as` cast.
        assert_eq!(tr_rect(&[1, 2, 3, 4]), Some((1, 2, 4, 6)));
        assert_eq!(tr_rect(&[70_000, 0, 1, 1]), Some((70_000, 0, 70_001, 1)));
        assert_eq!(tr_rect(&[i64::from(i32::MAX), 0, 1, 0]), None);
        assert_eq!(tr_rect(&[i64::from(i32::MAX) + 1, 0, 1, 1]), None);
        assert_eq!(tr_rect(&[1, 2, 3]), None);
        let mut w = World::new("t".into(), 40, 40);
        apply_tr_fill(&mut w, "0,0,1,1,70000;0,1,1,1,1");
        assert!(
            !w.tile(0, 0).unwrap().active(),
            "out-of-range kind drops the group"
        );
        assert!(w.tile(0, 1).unwrap().active(), "valid group still applies");
        assert_eq!(w.tile(0, 1).unwrap().kind, 1);
    }

    #[test]
    fn c2356_tr_pool_cells_become_inactive_pure_liquid() {
        // c2356-c2361: TR_POOL over an active sloped half-brick cell resets the
        // tile body while the wall, wall frame and paint survive.
        let mut t = Tile {
            kind: 1,
            wall: 2,
            wall_frame: 0x12,
            flags: FLAG_ACTIVE
                | tr_core::tile::FLAG_HALF_BRICK
                | tr_core::tile::FLAG_ACTUATOR
                | tr_core::tile::FLAG_INACTIVE,
            ..Default::default()
        };
        t.set_slope(2);
        t.set_paint(7);
        tr_pool_cell(&mut t, tr_core::tile::FLAG_LIQUID_LAVA);
        assert!(!t.active() && t.slope() == 0 && !t.half_brick());
        assert_eq!((t.kind, t.liquid, t.wall), (0, 255, 2));
        assert_eq!(t.flags, tr_core::tile::FLAG_LIQUID_LAVA);
        assert_eq!((t.wall_frame, t.paint()), (0x12, 7));
    }

    /// DW-1.6: `TR_SUNDIAL=1`/`TR_MOONDIAL=1` arm the dial fast-forwards at
    /// load (the pin block next to `TR_TIME` in `load_world`), flags only —
    /// the pins must not route through `sundialing()`/`moondialing()`, whose
    /// 8-day cooldown would mute the dial glow the screenshot pairs need.
    #[test]
    fn dw_1_6_load_world_pins_arm_dial_fast_forwards() {
        // A minimal `.trwld` through the real save path — `load_world` reads
        // a file (the scratch-file pattern of persist.rs's tests).
        let dir = crate::test_world_helpers::test_scratch("dw-1-6-pins");
        let path = dir.join("tr-dw-1-6-pins.trwld");
        save::save(
            &path,
            &World::new("pins".into(), 32, 32),
            &save::WorldSide::default(),
        )
        .unwrap();

        // `with_env_pins` holds `ENV_LOCK` across the mutation (Edition 2024:
        // env mutation is `unsafe`) and restores any pre-set TR_SUNDIAL/
        // TR_MOONDIAL afterwards — process-global env outlives this test.
        let (world, sections) = with_env_pins(
            &[("TR_SUNDIAL", Some("1")), ("TR_MOONDIAL", Some("1"))],
            || load_world(&path).expect("scratch world loads"),
        );
        crate::test_world_helpers::remove_scratch(&dir);

        assert!(
            world.fast_forward_to_dawn,
            "TR_SUNDIAL arms the dawn fast-forward"
        );
        assert!(
            world.fast_forward_to_dusk,
            "TR_MOONDIAL arms the dusk fast-forward"
        );
        assert!(
            sections.native.chests.is_empty(),
            "the scratch world has no chest records"
        );
        assert!(
            sections.native.banners.is_empty(),
            "the scratch world has no banner records"
        );
        assert_eq!(
            (world.sundial_cooldown, world.moondial_cooldown),
            (0, 0),
            "the pins set flags only, no cooldown"
        );
    }

    /// DW-1.6 (control): without the pins, the same scratch world loads with
    /// both fast-forward flags clear and cooldowns 0 — the arm is env-driven,
    /// not a `load_world` default.
    #[test]
    fn dw_1_6_absent_pins_leave_dial_flags_clear() {
        let dir = crate::test_world_helpers::test_scratch("dw-1-6-clear");
        let path = dir.join("tr-dw-1-6-clear.trwld");
        save::save(
            &path,
            &World::new("pins".into(), 32, 32),
            &save::WorldSide::default(),
        )
        .unwrap();
        // Both pins removed for the load; `with_env_pins` restores any
        // pre-set values afterwards instead of erasing the process env.
        let (world, _sections) = with_env_pins(
            &[("TR_SUNDIAL", None), ("TR_MOONDIAL", None)],
            || load_world(&path).expect("scratch world loads"),
        );
        crate::test_world_helpers::remove_scratch(&dir);

        assert!(!world.fast_forward_to_dawn && !world.fast_forward_to_dusk);
        assert_eq!((world.sundial_cooldown, world.moondial_cooldown), (0, 0));
    }

    /// f2 L1-1 — `IO/WorldFile.cs:2229` hands the dense kill array to
    /// `BannerSystem.Load`, so an App's banner seed for a `.wld` must read
    /// `World.banner_kill_counts`, NOT the (empty) native side section. The
    /// duplicate binding this pins used to shadow the world branch, so a
    /// retail save loaded zero banners.
    #[test]
    fn f2_l1_1_a_wld_banner_array_reaches_the_banner_seed() {
        let mut world = World::new("banners".into(), 32, 32);
        world.banner_kill_counts[5] = 12;
        world.banner_kill_counts[7] = 3;
        let mut sections = WorldSections::default();
        sections.from_wld = true;
        sections.native = save::WorldSide {
            banners: vec![save::BannerKill {
                banner: 1,
                kills: 99,
            }],
            ..Default::default()
        };
        assert_eq!(
            seeded_banner_kills(&world, &sections),
            vec![(5, 12), (7, 3)],
            "the .wld world array is the source (the native record is shadowed out)"
        );
        // A `.trwld` world reads the native side section instead.
        sections.from_wld = false;
        assert_eq!(seeded_banner_kills(&world, &sections), vec![(1, 99)]);
    }

    /// D5-1 — `WorldGen.cs:6779-6782`: the loaded `anglerWhoFinishedToday`
    /// list marks the quest finished for the named player; the SP collapse
    /// also sets `angler_quest_turned_in` so the next save keeps the list.
    #[test]
    fn d5_1_the_loaded_angler_list_marks_the_quest_finished() {
        let mut world = World::new("Angler".into(), 32, 32);
        world.angler_who_finished_today = vec!["Steve".into()];
        derive_angler_finished_from_list(&mut world, "Steve");
        assert!(world.angler_quest_finished, "the named player finished today");
        assert!(
            world.angler_quest_turned_in,
            "the SP collapse keeps the name across a save"
        );
        // A different character's name does not mark this player's quest.
        let mut other = World::new("Angler".into(), 32, 32);
        other.angler_who_finished_today = vec!["Alex".into()];
        derive_angler_finished_from_list(&mut other, "Steve");
        assert!(!other.angler_quest_finished);
        assert!(!other.angler_quest_turned_in);
    }
}

/// `GetNurseHealCost`'s boss-progression ladder inputs (`Main.cs:41133-41159`
/// + the expert x2 `:41161-41164` + the discount `:41165-41168`) — the
/// World's downed flags, the Discount Card's `discountAvailable` (R-03-5's
/// field) and `Main.expertMode` (`Main.cs:2700`: `Difficulty >= Expert`).
pub(crate) struct NurseCostFlags {
    pub downed_golem: bool,
    pub downed_plant_boss: bool,
    pub downed_mech_any: bool,
    pub hard_mode: bool,
    pub downed_boss3_or_queen_bee: bool,
    pub downed_boss2: bool,
    pub downed_boss1: bool,
    pub discount_available: bool,
    pub expert_mode: bool,
}

/// `GetNurseHealCost`'s core arithmetic (`Main.cs:41122-41170`): the missing
/// life plus the removable debuffs x100, the if/else-if ladder (the
/// Golem 200 ×, the Plant 150 ×, the mechs 100 ×, hardmode 60 ×, the
/// Skeletron/Queen-Bee pair 25 ×, boss2 10 ×, boss1 3 ×), the expert x2,
/// the Discount Card's `(int)((float)num * 0.8f)` truncation, then the
/// happiness adjustment.
pub(crate) fn nurse_heal_cost_for(
    missing: i32,
    debuff_count: i32,
    mood: f32,
    flags: &NurseCostFlags,
) -> i32 {
    let mut num = missing + debuff_count * 100;
    if flags.downed_golem {
        num *= 200;
    } else if flags.downed_plant_boss {
        num *= 150;
    } else if flags.downed_mech_any {
        num *= 100;
    } else if flags.hard_mode {
        num *= 60;
    } else if flags.downed_boss3_or_queen_bee {
        num *= 25;
    } else if flags.downed_boss2 {
        num *= 10;
    } else if flags.downed_boss1 {
        num *= 3;
    }
    // `Main.cs:41161-41164`: `if (expertMode) num *= 2;` — after the ladder,
    // before the Discount Card.
    if flags.expert_mode {
        num *= 2;
    }
    if flags.discount_available {
        num = (num as f32 * 0.8f32) as i32;
    }
    (num as f32 * mood) as i32
}

#[cfg(test)]
mod s1_g_7_tests {
    use super::*;

    #[test]
    fn forced_minimum_zoom_matches_the_c_sharp_computation() {
        // Main.cs:63694-63699: `val = screenWidth / MaxWorldViewSize.X`,
        // `ForcedMinimumZoom = max(max(1f, val), screenHeight /
        // MaxWorldViewSize.Y)` — the floor keeps the visible world inside the
        // 1920x1200 design size (Main.cs:758-762). At or below it the floor
        // is 1; either arm alone lifts it.
        assert_eq!(App::forced_minimum_zoom((1920.0, 1200.0)), 1.0);
        assert_eq!(App::forced_minimum_zoom((960.0, 600.0)), 1.0);
        assert!(
            (App::forced_minimum_zoom((2560.0, 1200.0)) - 2560.0 / 1920.0).abs() < f32::EPSILON
        );
        assert!(
            (App::forced_minimum_zoom((1920.0, 1440.0)) - 1440.0 / 1200.0).abs() < f32::EPSILON
        );
        assert!((App::forced_minimum_zoom((3840.0, 2400.0)) - 2.0).abs() < f32::EPSILON);
    }

    #[test]
    fn support_wide_screen_is_the_c_sharp_init_default() {
        // Main.cs:1927 (`Main.SupportWideScreen = false`): the port carries
        // no settings row for it, so the computed arm runs and the toggle
        // stays unported (S1-G-7). The arm itself: `Main.SupportWideScreen`
        // forces the floor to 1f (`:63697-63699`).
        assert!(!App::SUPPORT_WIDE_SCREEN);
    }
}

#[cfg(test)]
mod s1_e_18_tests {
    use super::*;

    /// `NPCChatText_DoNurseHeal` (`Main.cs:41172-41179`): inside the
    /// `BuyItem(healCost)` success arm, `AchievementsHelper.HandleNurseService`
    /// adds the paid copper to FREQUENT_FLYER's `Pay` float
    /// (`AchievementsHelper.cs:406-409`). A purse too short never reaches it.
    #[test]
    fn the_nurse_heal_credits_the_paid_copper_to_frequent_flyer() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut player = crate::player::Player::spawn(&app.world);
        player.hp = player.max_hp / 2;
        app.player = Some(player);
        let mut nurse = crate::npc::Npc::new(crate::npc::NpcKind::Nurse, 32.0, 100.0, 1, 0.0);
        nurse.hp = nurse.max_hp;
        app.npcs.push(nurse);
        // The heal reads the TALK-OPEN latch (`Player.cs:4377`) — the
        // vanilla opens the dialog before the Heal button exists.
        app.set_talk_npc(Some(0));
        let cost = app.nurse_heal_cost();
        assert!(cost > 0, "half life is a heal");
        // Shy of the price: the C# returns before `HandleNurseService`.
        app.coins = cost as u64 - 1;
        assert!(!app.nurse_heal());
        assert_eq!(pay(&app), 0);
        // The paid heal credits the exact copper and tops the life up.
        app.coins = cost as u64;
        assert!(app.nurse_heal());
        assert_eq!(pay(&app), cost);
        assert_eq!(
            app.player.as_ref().unwrap().hp,
            app.player.as_ref().unwrap().max_hp
        );
        assert_eq!(app.coins, 0);
    }

    /// FREQUENT_FLYER's `Pay` tracker value (`AchievementsHelper.cs:408`).
    fn pay(app: &App) -> i32 {
        app.achievements
            .list
            .iter()
            .find(|a| a.name == "FREQUENT_FLYER")
            .and_then(|a| a.tracker_values())
            .map_or(0, |(v, _)| v as i32)
    }

    /// W4-g58 nurse-latch fix: `GetNurseHealCost` (`Main.cs:41169`) reads the
    /// LATCHED `currentShoppingSettings.PriceAdjustment` — the talk-open
    /// write (`Player.SetTalkNPC`, `Player.cs:4377`, the `Main.cs:44073`
    /// HoverOverNPCs → `:44124` chain). Mood changes BETWEEN the talk and
    /// the heal do not change the cost; only a fresh `SetTalkNPC` re-latch
    /// picks the new mood up.
    #[test]
    fn the_nurse_cost_reads_the_talk_latch_not_a_fresh_mood() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut player = crate::player::Player::spawn(&app.world);
        player.hp = player.max_hp / 2;
        app.player = Some(player);
        // A HOMELESS Nurse: the NoHome sentinel (`ShopHelper.cs:332-339`)
        // rides the 1.5 clamp ceiling (`:182`) — position-independent.
        let mut nurse = crate::npc::Npc::new(crate::npc::NpcKind::Nurse, 32.0, 100.0, 1, 0.0);
        nurse.hp = nurse.max_hp;
        nurse.home = None;
        nurse.homeless = true; // A08-0068: `homeless` alone drives NoHome
        app.npcs.push(nurse);
        app.set_talk_npc(Some(0)); // the latch (`Player.cs:4377`)
        assert_eq!(app.shopping_settings.price_adjustment, 1.5);
        let cost = app.nurse_heal_cost();
        assert!(cost > 0);
        // House her AFTER the talk: a fresh ProcessMood would drop the
        // sentinel (LoveSpace ×0.95 → 0.95), but the C# cost reads the
        // latch — unchanged.
        app.npcs[0].home = Some((2, 6));
        app.npcs[0].homeless = false;
        assert_eq!(
            app.nurse_heal_cost(),
            cost,
            "mood changes between talk and heal do not change the price"
        );
        // A fresh latch (re-opening the talk) picks the new mood up.
        app.set_talk_npc(Some(0));
        assert!(
            app.nurse_heal_cost() < cost,
            "the re-latch reads the housed mood"
        );
    }

    /// W4-g58: `Player.SetTalkNPC`'s ≤0.82 achievement arm
    /// (`Player.cs:4379-4382` → `HandleSpecialEvent(20)` →
    /// `TALK_TO_NPC_AT_MAX_HAPPINESS`/"Do", `AchievementsHelper.cs:355-357`).
    /// The homeless sentinel (1.5) never fires it; a max-happiness housed
    /// NPC does — and ONLY that row completes (the "Do" flag is shared).
    #[test]
    fn the_max_happiness_talk_fires_only_its_achievement_row() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let mut nurse = crate::npc::Npc::new(crate::npc::NpcKind::Nurse, 32.0, 100.0, 1, 0.0);
        nurse.hp = nurse.max_hp;
        nurse.home = None; // the NoHome sentinel → 1.5
        nurse.homeless = true; // A08-0068
        app.npcs.push(nurse);
        app.set_talk_npc(Some(0));
        assert_eq!(app.shopping_settings.price_adjustment, 1.5);
        assert!(!app
            .achievements
            .list
            .iter()
            .any(|a| a.name == "TALK_TO_NPC_AT_MAX_HAPPINESS" && a.completed));
        // House her beside her LOVED Arms Dealer (`AllPersonalitiesModifier
        // .cs:61-82`, Love ×0.88) and a Princess (the universal LikePrincess
        // ×0.94, `:37-40`): LoveSpace ×0.95 × 0.88 × 0.94 = 0.78584 → 0.79
        // ≤ 0.82 (`ShopHelper.MaxHappinessAchievementPriceMultiplier`).
        app.npcs[0].home = Some((2, 6));
        app.npcs[0].homeless = false;
        let mut arms = crate::npc::Npc::new(crate::npc::NpcKind::ArmsDealer, 48.0, 100.0, 1, 0.0);
        arms.hp = arms.max_hp;
        arms.home = Some((3, 6));
        app.npcs.push(arms);
        let mut princess = crate::npc::Npc::new(crate::npc::NpcKind::Princess, 64.0, 100.0, 1, 0.0);
        princess.hp = princess.max_hp;
        princess.home = Some((4, 6));
        app.npcs.push(princess);
        app.set_talk_npc(Some(0));
        assert!(
            app.shopping_settings.price_adjustment <= 0.82,
            "the housed loved-neighbor mood {} is in the band",
            app.shopping_settings.price_adjustment
        );
        assert!(app
            .achievements
            .list
            .iter()
            .any(|a| a.name == "TALK_TO_NPC_AT_MAX_HAPPINESS" && a.completed));
        // The row-targeted hook: the other "Do" rows stay open.
        assert!(!app.achievements.list.iter().any(|a| a.name == "PET_THE_PET" && a.completed));
        assert!(!app.achievements.list.iter().any(|a| a.name == "FIND_A_FAIRY" && a.completed));
    }

    /// W4-f37 doc-sweep — `NPCChatText_DoNurseHeal`'s dialog ladder
    /// (`Main.cs:41182-41197`): the band reads the PRE-heal life against
    /// `statLifeMax2` — `< 0.25` → 227, `< 0.5` → 228, `< 0.75` → 229,
    /// else 230 — and the `HealEffect` text (`:41181`) carries the missing
    /// amount. The exact-quarter boundaries fall to the NEXT band (the
    /// compares are strict `<`).
    #[test]
    fn the_nurse_dialog_band_reads_the_pre_heal_life() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // (pre-heal life, expected LegacyDialog row) at max 400.
        for (hp, row) in [(99, 227), (100, 228), (199, 228), (200, 229), (299, 229), (300, 230)] {
            let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
            let mut player = crate::player::Player::spawn(&app.world);
            // Base cap 100 deliberately differs from the effective cap 400: a
            // regression that reads `max_hp` instead of `stat_life_max2` fails
            // every band boundary and the HealEffect amount below.
            player.max_hp = 100;
            // The band reads the EFFECTIVE cap (`Main.cs:41182-41197`'s
            // `statLifeMax2`), not the base `max_hp`.
            player.stat_life_max2 = 400;
            player.hp = hp;
            app.player = Some(player);
            app.npcs.push(crate::npc::Npc::new(
                crate::npc::NpcKind::Nurse,
                32.0,
                100.0,
                1,
                0.0,
            ));
            let cost = app.nurse_heal_cost();
            app.coins = cost as u64;
            assert!(app.nurse_heal());
            assert_eq!(
                app.npc_chat_text,
                crate::lang::dialog(row),
                "hp {hp} answers row {row}"
            );
            // The HealEffect text: the missing amount, HealLife colour.
            let t = app
                .combat_texts
                .iter()
                .find(|t| t.active)
                .expect("the heal text spawned");
            assert_eq!(t.text, (400 - hp).to_string());
            assert_eq!(t.color, crate::combat_text::HEAL_LIFE);
        }
    }

    /// W4-f37 doc-sweep — the refused heal (`Main.cs:41209-41224`): one
    /// `Next(3)` on the bare-`Main.rand` stand-in picks 52/53/54; the
    /// nothing-to-heal arm (`:41226-41245`) draws `Next(3)` then RE-DRAWS
    /// `Next(1, 3)` while ChildSafety is ON (both draws spend the stream),
    /// so the blood line 55 never answers under the gate.
    #[test]
    fn the_nurse_refusals_draw_the_dialog_rolls() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut player = crate::player::Player::spawn(&app.world);
        player.hp = player.max_hp / 2;
        app.player = Some(player);
        app.npcs.push(crate::npc::Npc::new(
            crate::npc::NpcKind::Nurse,
            32.0,
            100.0,
            1,
            0.0,
        ));
        let cost = app.nurse_heal_cost();
        // The poor purse: ONE Next(3) → 52 + roll.
        app.coins = cost as u64 - 1;
        let mut twin = app.rngs.global().clone();
        let roll = twin.next_max(3);
        assert!(!app.nurse_heal());
        assert_eq!(app.npc_chat_text, crate::lang::dialog(52 + roll));
        assert_eq!(*app.rngs.global(), twin, "one draw spent");
        // Nothing to heal, ChildSafety OFF (blood on): ONE Next(3) → 55+.
        app.player.as_mut().unwrap().hp = app.player.as_ref().unwrap().max_hp;
        app.sync_child_safety(Some(true)); // disabled = true → the gate OFF
        let mut twin = app.rngs.global().clone();
        let roll = twin.next_max(3);
        assert!(!app.nurse_heal());
        assert_eq!(app.npc_chat_text, crate::lang::dialog(55 + roll));
        assert_eq!(*app.rngs.global(), twin, "one draw spent");
        // ChildSafety ON (blood off): Next(3) THEN Next(1, 3) — two draws,
        // the second picks the line (56/57 only).
        app.sync_child_safety(Some(false));
        let mut twin = app.rngs.global().clone();
        let _first = twin.next_max(3);
        let roll = twin.next_range(1, 3);
        assert!(!app.nurse_heal());
        assert_eq!(app.npc_chat_text, crate::lang::dialog(55 + roll));
        assert!((56..=57).contains(&(55 + roll)), "the blood line drops");
        assert_eq!(*app.rngs.global(), twin, "two draws spent");
    }

    /// W4-g21 — `NPCChatText_DoNurseHeal`'s two cues (`Main.cs:41174`,
    /// `:41180`): sound 12 plays FIRST on every button press (even a refused
    /// heal), sound `Item4` only inside the `BuyItem` success arm. The
    /// Item4 case-2 pitch roll draws ONE `Next(-6,7)` on the bare-`Main.rand`
    /// stand-in (the click runs outside every swap); the `GetRandomPitch`
    /// NextFloat rides the audio-only `sound_style_random`.
    #[test]
    fn w4_g21_the_nurse_heal_plays_the_tick_then_the_coins_cue() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut player = crate::player::Player::spawn(&app.world);
        player.hp = player.max_hp / 2;
        app.player = Some(player);
        app.npcs.push(crate::npc::Npc::new(
            crate::npc::NpcKind::Nurse,
            32.0,
            100.0,
            1,
            0.0,
        ));
        let cost = app.nurse_heal_cost();
        assert!(cost > 0);
        // The refused heal (`:41174`): the tick still plays, no Item4.
        app.coins = 0;
        let before = app.audio.played_count();
        assert!(!app.nurse_heal());
        assert_eq!(app.audio.played_count(), before + 1, "only the tick");
        // The paid heal: the refusal's tick above + this press's tick + Item4,
        // then HealEffect's CombatText jitters (which play NO sound,
        // `Player.cs:4511-4518`). The Item4 case-2 pitch roll draws ONE
        // `Next(-6,7)` (`:41180`) BEFORE the two `spawn` jitter draws
        // (`:41181`, `CombatText.cs:88-89`).
        app.coins = cost as u64;
        let (w, h) = {
            let p = app.player.as_ref().unwrap();
            (p.width, p.height)
        };
        let mut witness = app.rngs.global().clone();
        witness.next_range(-6, 7); // `LegacySoundPlayer.cs:634`'s default arm
        witness.next_range(-((w * 0.5) as i32), (w * 0.5) as i32 + 1);
        witness.next_range(-((h * 0.5) as i32), (h * 0.5) as i32 + 1);
        assert!(app.nurse_heal());
        // `before` predates the REFUSED press, whose sound-12 tick also played
        // (`SoundEngine.PlaySound(12)` is above `healCost > 0`, `Main.cs:41174`).
        assert_eq!(
            app.audio.played_count(),
            before + 3,
            "refused tick + tick + Item4"
        );
        assert_eq!(
            *app.rngs.global(),
            witness,
            "one pitch draw then the two CombatText jitters, in order"
        );
    }

    /// a13-mod-09-1 — `Main.GetNurseHealCost`'s expert x2
    /// (`Main.cs:41161-41164`): `if (expertMode) num *= 2;`, applied AFTER the
    /// boss-progression ladder and BEFORE the Discount Card's
    /// `(int)((float)num * 0.8f)`.
    #[test]
    fn the_nurse_cost_applies_the_expert_double_before_the_discount() {
        let flags = |expert_mode: bool, discount_available: bool, downed_boss1: bool| {
            NurseCostFlags {
                downed_golem: false,
                downed_plant_boss: false,
                downed_mech_any: false,
                hard_mode: false,
                downed_boss3_or_queen_bee: false,
                downed_boss2: false,
                downed_boss1,
                discount_available,
                expert_mode,
            }
        };
        // 50 missing life + one debuff (100) = 150; expert doubles it.
        assert_eq!(nurse_heal_cost_for(50, 1, 1.0, &flags(false, false, false)), 150);
        assert_eq!(nurse_heal_cost_for(50, 1, 1.0, &flags(true, false, false)), 300);
        // The order: 7 missing * the boss1 x3 = 21, expert 42, *0.8 = 33.6 →
        // 33 (`(int)` truncation). A discount-first order would give 32.
        assert_eq!(nurse_heal_cost_for(7, 0, 1.0, &flags(true, true, true)), 33);
    }
}

#[cfg(test)]
mod w4_g86_icon_cache_tests {
    //! W4-g86 — the g81 carry's `ItemIconCacheUpdate`/`Verification` pair
    //! (`Main.cs:47754-47779`), the 10-frame tool-icon linger. WRITTEN NOT
    //! RUN (code-only lane). Zero RNG — the pair is distance/countdown
    //! maths only.
    use super::*;

    fn cache_app() -> App {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        // Hold the Iron Pickaxe so the kind-switch arm stays quiet.
        app.inventory[app.selected].kind = 1;
        app.inventory[app.selected].count = 1;
        app.mouse_pos = Vec2::new(100.0, 100.0);
        app
    }

    /// `ItemIconCacheUpdate` (`Main.cs:47754-47759`): the re-arm records the
    /// update-time `SetZoom_MouseInWorld` pointer + the tool kind + 10 frames.
    #[test]
    fn w4_g86_the_cache_update_pins_position_kind_and_ten_frames() {
        let mut app = cache_app();
        app.item_icon_cache_update(1);
        assert_eq!(app.item_icon_cache_pos, Vec2::new(100.0, 100.0));
        assert_eq!(app.item_icon_cache_kind, 1);
        assert_eq!(app.item_icon_cache_time, 10);
        // RenderZoom != 1 stores `half + (mouse - half) / RenderZoom`
        // (`PlayerInput.cs:2570-2575`), int-truncated — not the raw pointer.
        let screen = Vec2::new(app.screen_size().0, app.screen_size().1);
        let half = screen * 0.5;
        app.zoom = 2.0;
        // A09-0057: the update pass divides by the previous draw's RenderZoom.
        app.last_draw_zoom = 2.0;
        app.mouse_pos = Vec2::new(half.x + 9.0, half.y - 1.0);
        app.item_icon_cache_update(1);
        let p = half + (app.mouse_pos - half) / app.render_zoom(screen);
        assert_eq!(
            app.item_icon_cache_pos,
            Vec2::new((p.x as i32) as f32, (p.y as i32) as f32),
            "RenderZoom 2 stores the zoomed MouseInWorld point"
        );
        assert_ne!(app.item_icon_cache_pos, app.mouse_pos, "not the raw pointer");
    }

    /// `ItemIconCacheVerification` (`Main.cs:47761-47779`): a STILL mouse
    /// (distance 0) never decrements — the linger holds its full 10 frames
    /// while the tool stays selected and the pointer parks.
    #[test]
    fn w4_g86_a_still_mouse_holds_the_linger() {
        let mut app = cache_app();
        app.item_icon_cache_update(1);
        for _ in 0..30 {
            app.item_icon_cache_verification();
        }
        assert_eq!(app.item_icon_cache_time, 10, "num == 0 skips the decay");
    }

    /// A 1-4 px move decrements ONE frame per verification (`:47766-47769`),
    /// a >4 px move zeroes outright (`:47770-47773` — strictly greater: a
    /// move of exactly 4 only decrements).
    #[test]
    fn w4_g86_small_moves_decay_big_moves_zero() {
        let mut app = cache_app();
        app.item_icon_cache_update(1);
        // Exactly 4 px: decrement only (`num > 4f` is false).
        app.mouse_pos = Vec2::new(104.0, 100.0);
        app.item_icon_cache_verification();
        assert_eq!(app.item_icon_cache_time, 9);
        // 5 px from the CACHE position: the float `Vector2.Distance` (`:47765`,
        // `> 4f` at `:47770`) zeroes the linger.
        app.mouse_pos = Vec2::new(105.0, 100.0);
        app.item_icon_cache_verification();
        assert_eq!(app.item_icon_cache_time, 0);
        // A dead linger never re-arms through verification alone.
        app.item_icon_cache_verification();
        assert_eq!(app.item_icon_cache_time, 0);
    }

    /// The selected-item switch zeroes the linger even with a still mouse
    /// (`:47774-47777` — `_itemIconCacheSelectedItemID !=
    /// inventory[selectedItem].type`).
    #[test]
    fn w4_g86_a_selected_item_switch_zeroes_the_linger() {
        let mut app = cache_app();
        app.item_icon_cache_update(1);
        app.inventory[app.selected].kind = 3509; // the Copper Pickaxe
        app.item_icon_cache_verification();
        assert_eq!(app.item_icon_cache_time, 0);
    }

    /// a13-mod-03-1 (HIGH): the dust cull origin is zoom-independent — the C#
    /// `Main.screenPosition` uses `Camera.UnscaledSize` (`Main.cs:64278-64281`,
    /// `PlayerInput.cs:2559` restores it undivided), so `spawn_ctx_from` must
    /// ignore its zoom argument and produce `camera - screen*0.5`.
    #[test]
    fn a13_mod_03_1_the_spawn_ctx_origin_is_zoom_independent() {
        let camera = Vec2::new(1000.0, 500.0);
        let screen = Vec2::new(1600.0, 900.0);
        let one = spawn_ctx_from(false, false, camera, screen, 1.0, 4000);
        let two = spawn_ctx_from(false, false, camera, screen, 2.0, 4000);
        assert_eq!(one.screen_position, Vec2::new(200.0, 50.0));
        assert_eq!(
            two.screen_position, one.screen_position,
            "zoom must not shift the unscaled cull origin"
        );
        assert_eq!(one.screen_size, screen);
    }
}

#[cfg(test)]
mod dye_pin_tests {
    use super::*;

    /// DW-2.3: the `TR_DYE`/`TR_DMOUNT` pin parses — positional fills,
    /// garbage and empty entries stay empty slots.
    #[test]
    fn tr_dye_pin_fills_positionally_and_forgives_garbage() {
        let dyes = crate::env::parse_tr_dye("1007, 1015 ,, 1023");
        assert_eq!(dyes[0], 1007);
        assert_eq!(dyes[1], 1015);
        assert_eq!(dyes[2], 0, "empty entry leaves the slot empty");
        assert_eq!(dyes[3], 1023);
        assert_eq!(dyes[4..], [0; 6]);
        assert_eq!(crate::env::parse_tr_dye(""), [0; 10]);
        assert_eq!(crate::env::parse_tr_dye("nope,x")[..2], [0, 0]);
        // Overlong lists clip to the ten dye slots.
        assert_eq!(
            crate::env::parse_tr_dye("1,2,3,4,5,6,7,8,9,10,11,12")[9],
            10
        );
    }

    #[test]
    fn tr_dmount_pin_parses_one_kind() {
        assert_eq!(crate::env::parse_tr_dmount("1007"), 1007);
        assert_eq!(crate::env::parse_tr_dmount(" 2871 "), 2871);
        assert_eq!(crate::env::parse_tr_dmount("nope"), 0);
        assert_eq!(crate::env::parse_tr_dmount(""), 0);
    }
}
/// S1-P-i44 — the shop TRANSACTION witnesses: the buy lands on the CURSOR
/// (`ItemSlot.HandleShopSlot`, `ItemSlot.cs:2013-2074`), the sell pays the
/// purse and re-stocks the sold units (`Player.SellItem` 35505-35667 +
/// `Chest.AddItemToShop` 666), the sellback memo refunds the bought units at
/// their buy price, and the close clears the memo
/// (`Main.UpdateOldNPCShop`, `Main.cs:18484-18491`). Written, not run.
#[cfg(test)]
mod s1_p_i44_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// An open Merchant shop with the base stock, mood 1 and a funded
    /// purse. The stock resolves through the same seam the open uses.
    fn shop_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.shop_npc = Some(0);
        app.shop_stock =
            crate::shop::resolve_stock_entries(1, &crate::shop::ShopFlags::default(), &[]);
        app.shop_mood = 1.0;
        // W4-g58 final: the transactions read the TALK latch
        // (`shopping_settings.price_adjustment`, `Player.cs:35696-35735`);
        // the fixture's mood 1 is the NotInShop default — pinned here so
        // the price witnesses read the latch, not the stale shop capture.
        app.shopping_settings.price_adjustment = 1.0;
        app.coins = 1_000_000;
        app
    }

    fn held(kind: u16, count: u32) -> ItemSlot {
        ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count,
            prefix: 0,
        }
    }

    #[test]
    fn the_buy_charges_the_purse_and_lands_on_the_cursor() {
        // `ItemSlot.cs:2037-2066`: the Mining Helmet 88 costs its 40000
        // store value at mood 1; the unit rides `Main.mouseItem`, NOT the
        // inventory grid; the sellback memo records the purchase.
        let mut app = shop_app();
        assert_eq!(app.shop_stock[0].item, 88);
        assert!(app.buy_shop_item(0));
        assert_eq!(app.coins, 1_000_000 - 40000);
        assert_eq!((app.mouse_item.kind, app.mouse_item.count), (88, 1));
        assert!(app.inventory.iter().all(|s| s.count == 0), "no grid deposit");
        assert_eq!(app.shop_sellback.get_amount(88, 0), 1);
        // A second unit stacks on the cursor and the memo.
        assert!(app.buy_shop_item(0));
        assert_eq!(app.mouse_item.count, 2);
        assert_eq!(app.shop_sellback.get_amount(88, 0), 2);
        // The plain stock row never depletes (`:2068` gates on buyOnce).
        assert_eq!(app.shop_stock[0].stack, 1);
    }

    #[test]
    fn the_short_purse_refuses_the_buy() {
        // `Player.BuyItem`'s gate (`Player.cs:35748-35751`): nothing moves.
        let mut app = shop_app();
        app.coins = 39_999;
        assert!(!app.buy_shop_item(0));
        assert_eq!(app.coins, 39_999);
        assert_eq!(app.mouse_item.count, 0);
        assert_eq!(app.shop_sellback.get_amount(88, 0), 0);
    }

    #[test]
    fn the_happiness_and_discount_ride_the_buy_charge() {
        // `Player.cs:35724` — the LATCHED mood multiplies the buy; `:35710`
        // — the Discount Card truncates ×0.8 first.
        let mut app = shop_app();
        app.shopping_settings.price_adjustment = 0.75;
        assert!(app.buy_shop_item(0));
        assert_eq!(app.coins, 1_000_000 - 30000);
        let mut app = shop_app();
        app.discount_available = true;
        assert!(app.buy_shop_item(0));
        assert_eq!(app.coins, 1_000_000 - 32000);
    }

    #[test]
    fn the_buy_once_row_depletes_and_turns_to_air() {
        // `ItemSlot.cs:2068-2071`: a buyOnce row loses one unit per buy and
        // `SetDefaults(0)` at zero; the memo never records it (`:2062`).
        let mut app = shop_app();
        app.shop_stock.push(crate::shop::ShopEntry {
            item: 9,
            when: crate::shop::StockWhen::Always,
            shop_custom_price: None,
            shop_special_currency: -1,
            buy_once: true,
            is_a_shop_item: false,
            prefix: 0,
            stack: 2,
            value: None,
        });
        let slot = app.shop_stock.len() - 1;
        assert!(app.buy_shop_item(slot));
        assert_eq!(app.shop_stock[slot].stack, 1);
        assert_eq!(app.shop_sellback.get_amount(9, 0), 0, "no memo on buyOnce");
        assert!(app.buy_shop_item(slot));
        assert_eq!(app.shop_stock[slot].item, 0, "the depleted row is air");
        assert_eq!(app.shop_stock[slot].stack, 0);
        assert!(!app.buy_shop_item(slot), "an air row sells nothing");
    }

    #[test]
    fn the_sell_pays_the_purse_at_a_fifth() {
        // `Player.cs:35505-35527`: the Torch 8 (value 50) sells 50/5 = 10
        // per unit × the stack; a value-0 item refuses.
        let mut app = shop_app();
        let payout = app.sell_item(&held(8, 7));
        assert_eq!(payout, 70);
        assert_eq!(app.coins, 1_000_000 + 70);
        // The value-0 refusal (`:35508-35511`) pays nothing.
        let before = app.coins;
        assert_eq!(app.sell_item(&held(9, 5)), 0);
        assert_eq!(app.coins, before);
    }

    #[test]
    fn the_sellback_refund_pays_the_buy_price_back() {
        // The round trip: buy 3 helmets (40000 each), sell all 3 — the
        // memo refunds every unit at its buy price (`Player.cs:35528-35532`),
        // so the purse returns to its start and the shop gains NO row
        // (`Chest.cs:666-672`).
        let mut app = shop_app();
        for _ in 0..3 {
            assert!(app.buy_shop_item(0));
        }
        assert_eq!(app.coins, 1_000_000 - 120000);
        let stock_len = app.shop_stock.len();
        let item = app.mouse_item;
        let payout = app.sell_item(&item);
        assert_eq!(payout, 120000, "3 × the 40000 buy price");
        assert_eq!(app.coins, 1_000_000);
        crate::shop::add_item_to_shop(&mut app.shop_stock, &mut app.shop_sellback, &item);
        assert_eq!(app.shop_stock.len(), stock_len, "bought goods never re-stock");
        assert_eq!(app.shop_sellback.get_amount(88, 0), 0);
    }

    #[test]
    fn the_sell_prices_the_prefixed_instance() {
        // `Item.Prefix(1)` only applies on a prefixable kind (`Item.cs:509-512`,
        // CanHavePrefixes) and scales the value by the squared multiplier
        // (`Item.cs:609-610`). The Keen Copper Shortsword 3507 (value 350) is
        // worth 350 × 1.12² = 439 (`shop.rs`'s seed vector), selling 439 / 5 = 87.
        let mut app = shop_app();
        let item = ItemSlot {
            prefix: 1,
            ..held(3507, 1)
        };
        assert_eq!(app.sell_item(&item), 87);
    }

    #[test]
    fn the_close_clears_the_stock_and_the_memo() {
        // `Main.UpdateOldNPCShop` (`Main.cs:18484-18491`): the index change
        // clears the sellback helper; `close_shop` is the port's index-0.
        let mut app = shop_app();
        assert!(app.buy_shop_item(0));
        assert!(app.shop_sellback.get_amount(88, 0) > 0);
        app.close_shop();
        assert!(app.shop_npc.is_none());
        assert!(app.shop_stock.is_empty());
        assert_eq!(app.shop_sellback.get_amount(88, 0), 0);
        assert_eq!(app.shop_mood, 1.0);
    }

    /// W4-g58 final — the buy/sell transactions read the TALK-OPEN LATCH
    /// (`Player.GetItemExpectedPrice`, `Player.cs:35696-35735`:
    /// `currentShoppingSettings.PriceAdjustment`, the ONLY write site
    /// `Player.SetTalkNPC` `Player.cs:4377`), NOT the shop-open `shop_mood` capture.
    /// The vanilla shop button's Condition requires `TalkNPCType ==
    /// npc.type` (`NPCInteractions.cs:59-62`), so the latch is always live
    /// at the transaction; a stale shop capture and a post-latch housing
    /// change must not move the price.
    #[test]
    fn the_buy_and_sell_read_the_talk_latch_not_the_shop_capture() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = shop_app();
        // A HOMELESS Merchant: the NoHome sentinel rides the 1.5 ceiling
        // (`ShopHelper.cs:332-339` → the `:182` clamp).
        let mut merchant = crate::npc::Npc::new(crate::npc::NpcKind::Merchant, 32.0, 100.0, 1, 0.0);
        merchant.hp = merchant.max_hp;
        merchant.home = None;
        merchant.homeless = true; // A08-0068: `homeless` alone drives NoHome
        app.npcs.push(merchant);
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.set_talk_npc(Some(0)); // the latch (`Player.cs:4377`)
        assert_eq!(app.shopping_settings.price_adjustment, 1.5);
        // The stale shop capture says 1.0 — the C# charge ignores it:
        // the Mining Helmet 88 (40000) buys at 40000 × 1.5 = 60000
        // (`:35724`, the f32 multiply is exact here), NOT 40000.
        app.shop_mood = 1.0;
        assert!(app.buy_shop_item(0));
        assert_eq!(app.coins, 1_000_000 - 60000, "the latched 1.5 prices the buy");
        // The sell DIVIDES (`:35725`): 40000 / 1.5f = 26666.666 → banker's
        // 26667, /5 = 5333 per unit; the sellback memo refunds the bought
        // unit at its 60000 buy price (`Player.cs:35528-35532`), so the
        // one-unit round trip pays 5333 + (60000 − 5333) = 60000.
        let item = app.mouse_item;
        assert_eq!((item.kind, item.count), (88, 1));
        let payout = app.sell_item(&item);
        assert_eq!(payout, 60000, "the memo refund rides the latched buy price");
        assert_eq!(app.coins, 1_000_000, "the round trip is purse-neutral");
        // A fresh helmet (no memo) sells at the plain latched divide:
        // 26667 / 5 = 5333.
        app.shop_sellback.clear();
        assert_eq!(app.sell_item(&held(88, 1)), 5333);
        // House him AFTER the latch: a fresh mood pass would drop the
        // sentinel (LoveSpace ×0.95 → 0.95), but the transactions read the
        // latch — the buy still charges 60000.
        app.npcs[0].home = Some((2, 6));
        app.npcs[0].homeless = false;
        app.mouse_item = crate::item::EMPTY_SLOT;
        let coins = app.coins;
        assert!(app.buy_shop_item(0));
        assert_eq!(
            app.coins,
            coins - 60000,
            "the post-latch housing change is inert (the latched 1.5 prices)"
        );
        // A re-latch picks the new mood up: the housed Merchant alone is
        // LoveSpace ×0.95 (`ShopHelper.cs:151-155`). His biome rows are
        // Like Forest / Dislike Desert (`PersonalityDatabasePopulator.cs:
        // 32-36`) — neither matches the flow world's player centre (tile
        // 4,3): the beach band holds (x=4 < 380, y=3 ≤ the ocean level
        // (2+3.6)/2+40 = 42.8) so Forest fails via `zone_beach`, and the
        // Merchant carries no Ocean row. The mood is 0.95 → the buy
        // charges 40000 × 0.95 = 38000.
        app.set_talk_npc(Some(0));
        assert_eq!(app.shopping_settings.price_adjustment, 0.95);
        app.mouse_item = crate::item::EMPTY_SLOT;
        let coins = app.coins;
        assert!(app.buy_shop_item(0));
        assert_eq!(app.coins, coins - 38000, "the re-latch reads the housed mood");
    }

    #[test]
    fn the_inventory_close_closes_the_shop() {
        // `Main.cs:42878`: `npcShop > 0 && (!playerInventory ||
        // talkNPC == -1)` → `SetNPCShopIndex(0)`.
        let mut app = shop_app();
        // A live talk: the close rule fires on either half, and the fixture
        // opens a shop while the inventory is already up (`talkNPC == -1`
        // alone closes — `Main.cs:42878`).
        app.talk_npc = Some(0);
        app.update_shop_close();
        assert!(app.shop_npc.is_some(), "the open inventory keeps the shop");
        app.inventory_open = false;
        app.update_shop_close();
        assert!(app.shop_npc.is_none());
        assert!(app.shop_stock.is_empty());
    }

    // — W4-d122 shop currency: the medal-buy witnesses (`Player.BuyItem`'s
    // custom-currency arm, `Player.cs:35737-35742` → `CustomCurrencyManager.
    // BuyItem`, `CustomCurrencyManager.cs:69-119`). Written, not run
    // (code-only). —

    fn medals(count: u32) -> ItemSlot {
        ItemSlot {
            kind: crate::custom_currency::DEFENDER_MEDAL_ITEM,
            name: crate::registry::name(crate::custom_currency::DEFENDER_MEDAL_ITEM),
            count,
            prefix: 0,
        }
    }

    /// A Tavernkeep medal row: the 15-medal tier-2 Flameburst Rod 3819
    /// (`Chest.cs:3004-3006`), currency 0, raw price 15.
    fn medal_stock_app() -> App {
        let mut app = shop_app();
        app.player = Some(Player::spawn(&app.world));
        app.shop_stock = vec![crate::shop::ShopEntry {
            item: 3819,
            when: crate::shop::StockWhen::Always,
            shop_custom_price: Some(15),
            shop_special_currency: crate::custom_currency::DEFENDER_MEDALS,
            buy_once: false,
            is_a_shop_item: false,
            prefix: 0,
            stack: 1,
            value: None,
        }];
        app
    }

    #[test]
    fn the_medal_buy_spends_the_wallet_not_the_purse() {
        // `CustomCurrencyManager.BuyItem` (`:72-77`/`:114`): the inventory
        // medal stack pays; `App.coins` never moves; the sellback memo
        // stays empty (`ItemSlot.cs:2062`'s `shopSpecialCurrency == -1`
        // half); the unit lands on the cursor like every shop buy.
        let mut app = medal_stock_app();
        app.inventory[0] = medals(30);
        assert!(app.buy_shop_item(0));
        assert_eq!(app.inventory[0].count, 15, "15 medals consumed");
        assert_eq!(app.coins, 1_000_000, "the purse is untouched");
        assert_eq!((app.mouse_item.kind, app.mouse_item.count), (3819, 1));
        assert_eq!(app.shop_sellback.get_amount(3819, 0), 0, "no medal memo");
        // The raw price ignores the mood AND the Discount Card
        // (`Player.cs:35698-35702`'s early return): the second buy still
        // costs the raw 15 (a discounted/mooded 9 would leave 6 behind).
        app.shop_mood = 0.75;
        app.discount_available = true;
        assert!(app.buy_shop_item(0));
        assert_eq!(app.inventory[0].count, 0, "drained (the type is kept)");
    }

    #[test]
    fn the_medal_buy_spends_the_banks_after_the_inventory() {
        // The spend order (`CustomCurrencySingleCoin.cs:30-67` over
        // `BuyItem`'s `:89-93` container list): inventory first, then
        // bank/bank2/bank3/bank4.
        let mut app = medal_stock_app();
        app.inventory[3] = medals(10);
        let p = app.player.as_mut().unwrap();
        p.banks[0][0] = medals(5);
        p.banks[1][7] = medals(50);
        assert!(app.buy_shop_item(0));
        assert_eq!(app.inventory[3].count, 0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(p.banks[0][0].count, 0, "the piggy bank paid the last 5");
        assert_eq!(p.banks[1][7].count, 50, "the safe untouched");
    }

    #[test]
    fn the_short_medal_wallet_refuses_and_restores() {
        // `CustomCurrencyManager.cs:77-80`: 14 < 15 refuses before any
        // spend; the cursor/purse/stock stay put. The full-cache restore
        // (`CustomCurrencySingleCoin.cs:68-72`) is pinned in
        // `custom_currency.rs`'s own witnesses.
        let mut app = medal_stock_app();
        app.inventory[0] = medals(14);
        assert!(!app.buy_shop_item(0));
        assert_eq!(app.inventory[0].count, 14, "nothing moved");
        assert_eq!(app.mouse_item.count, 0);
        assert_eq!(app.coins, 1_000_000);
        assert_eq!(app.shop_stock[0].stack, 1);
        // A funded purse does NOT rescue a medal row (the currencies are
        // separate — `Player.cs:35737-35742` never reads the coin count).
        app.coins = 999_999_999;
        assert!(!app.buy_shop_item(0));
        // No player = no wallet: the medal row refuses (the C# always has
        // a local player; the port's headless None is the safe refusal).
        let mut no_player = medal_stock_app();
        no_player.player = None;
        assert!(!no_player.buy_shop_item(0));
    }
}

#[cfg(test)]
mod w4_e18_map_drag_capture_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// W4-e18 residual census (written, not run - code-only): the drag's
    /// `!CaptureManager.Instance.UsingMap` gate (`Main.cs:56849`). With the
    /// capture interface active and its EdgeSelection mode (mode 0 always
    /// answers true, `CaptureInterface.cs:100-103`) the whole drag block
    /// skips - the position does not move AND the grab anchor stays stale
    /// (the C# touches neither grabMapX/Y inside the skipped block).
    #[test]
    fn w4_e18_the_capture_using_map_gate_skips_the_whole_drag_block() {
        let mut app = flow_app(None, vec![], vec![]);
        // A real-sized world: map_clamp_pos's 10..width-10 range inverts on
        // the 8x8 fixture (f32::clamp panics on min > max).
        app.world = tr_core::World::new("drag".into(), 260, 200);
        app.map = Some(map::WorldMap::new(&app.world));
        app.map.as_mut().unwrap().open = true;
        // Park inside the clamp so the tail clamp cannot masquerade as a pan.
        app.map.as_mut().unwrap().pos = [50.0, 50.0];
        app.mine_down = true;
        app.map_grab = Some([100.0, 100.0]);
        app.mouse_pos = Vec2::new(140.0, 120.0);
        // Capture active, mode 0 (EdgeSelection) -> UsingMap true.
        app.capture.interface.active = true;
        app.capture.interface.selected_mode = 0;
        let pos_before = app.map.as_ref().unwrap().pos;
        app.update_map_input();
        let m = app.map.as_ref().unwrap();
        assert_eq!(m.pos, pos_before, "the UsingMap gate skipped the pan");
        assert_eq!(app.map_grab, Some([100.0, 100.0]), "the anchor stays stale");
        // Deactivating the interface flips UsingMap false
        // (`CaptureManager.cs:44-54`) and the drag runs.
        app.capture.interface.active = false;
        app.update_map_input();
        assert_eq!(app.map_grab, Some([140.0, 120.0]), "the anchor re-grabs");
    }

    /// W4-f46 shared-gap close (written, not run - code-only): each held
    /// movement row cancels an armed pylon pan target
    /// (`Player.cs:24954`/`:24959`/`:24964`/`:24969` — every arm sets
    /// `PanTargetMapFullscreen = false` before its pan step); the gap both
    /// overlay siblings (f29/e17) missed. Without a movement key held the
    /// armed target survives the input pass (the lerp step is the overlay
    /// pick's seam, not this fn's).
    #[test]
    fn w4_f46_movement_keys_cancel_the_fullscreen_pan_target() {
        let mut app = flow_app(None, vec![], vec![]);
        // Width 320 keeps map_scale_clamp's floor (1280/320*0.599 ≈ 2.396)
        // under the 2.5 default, so the scale — and the step — stay fixed.
        app.world = tr_core::World::new("pancancel".into(), 320, 200);
        app.map = Some(map::WorldMap::new(&app.world));
        let m = app.map.as_mut().unwrap();
        m.open = true;
        m.pos = [50.0, 50.0];
        m.pan_target = Some([80.0, 80.0]);
        let step = 16.0 / m.scale;
        // No movement held: the target survives.
        app.update_map_input();
        assert_eq!(app.map.as_ref().unwrap().pan_target, Some([80.0, 80.0]));
        // Each of the four rows cancels it (`cUp/cDown/cLeft/cRight`,
        // `Main.cs:2161-2167`, defaults W/S/A/D) and pans once.
        for (code, axis, delta) in [
            (KeyCode::KeyW, 1usize, -step),
            (KeyCode::KeyS, 1, step),
            (KeyCode::KeyA, 0, -step),
            (KeyCode::KeyD, 0, step),
        ] {
            let m = app.map.as_mut().unwrap();
            m.pan_target = Some([80.0, 80.0]);
            let before = m.pos[axis];
            app.keys.insert(code);
            app.update_map_input();
            app.keys.remove(&code);
            let m = app.map.as_ref().unwrap();
            assert_eq!(m.pan_target, None, "{code:?} clears the pan target");
            assert_eq!(m.pos[axis], before + delta, "{code:?} pans once");
        }
    }
}

#[cfg(test)]
mod w4_f46_minimap_zoom_key_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// W4-f46 closeout census (written, not run - code-only): the held
    /// `MapZoomIn` row (`Player.cs:25089-25098`) scales `Main.mapMinimapScale`
    /// by 1.025 once per update while `mapStyle == 1` and the map is NOT
    /// fullscreen; the row is the rebindable `cMapZoomIn` (default `Add`,
    /// `Main.cs:2233`), not a fixed key.
    #[test]
    fn w4_f46_held_zoom_in_scales_the_minimap_by_the_button_constant() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("zoom".into(), 260, 200);
        app.map = Some(map::WorldMap::new(&app.world));
        app.settings.map_enabled = true;
        app.map_style = 1;
        app.keys.insert(KeyCode::NumpadAdd); // `key_name` -> "Add"
        app.update_minimap_zoom_keys();
        let m = app.map.as_ref().unwrap();
        assert_eq!(m.minimap_scale, 1.05 * ui::minimap::ZOOM_IN_MULTIPLIER);
        // Rebinding moves the row (`Main.cs:4618`'s single-key profile).
        app.map_binds[crate::input_map::MapAction::ZoomIn.index()] = "PageUp".into();
        app.update_minimap_zoom_keys();
        let after = app.map.as_ref().unwrap().minimap_scale;
        assert_eq!(after, 1.05 * ui::minimap::ZOOM_IN_MULTIPLIER, "Add is free now");
        app.keys.clear();
        app.keys.insert(KeyCode::PageUp);
        app.update_minimap_zoom_keys();
        assert_eq!(
            app.map.as_ref().unwrap().minimap_scale,
            after * ui::minimap::ZOOM_IN_MULTIPLIER
        );
    }

    /// W4-f46 closeout census: the style/fullscreen gates — the C# block is
    /// the `else` of `if (Main.mapFullscreen)` (`Player.cs:25076-25087`)
    /// and its `Main.mapStyle == 1` arm (`:25089`, no `mapEnabled` check —
    /// the scale moves even with the map system dark; the draw is what goes
    /// off). Style 0/2 and the open fullscreen map leave the minimap scale
    /// alone (the fullscreen zoom keys ride `update_map_input` on
    /// `mapFullscreenScale` instead).
    #[test]
    fn w4_f46_zoom_keys_gate_on_style_one_and_not_fullscreen() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("zoomgate".into(), 260, 200);
        app.map = Some(map::WorldMap::new(&app.world));
        app.settings.map_enabled = true;
        app.keys.insert(KeyCode::NumpadAdd);
        let before = app.map.as_ref().unwrap().minimap_scale;
        app.map_style = 0;
        app.update_minimap_zoom_keys();
        app.map_style = 2;
        app.update_minimap_zoom_keys();
        assert_eq!(app.map.as_ref().unwrap().minimap_scale, before);
        app.map_style = 1;
        app.map.as_mut().unwrap().open = true;
        app.update_minimap_zoom_keys();
        assert_eq!(app.map.as_ref().unwrap().minimap_scale, before);
        // mapEnabled off does NOT gate the C# arm (`:25089` checks only the
        // style) — the scale still moves.
        app.map.as_mut().unwrap().open = false;
        app.settings.map_enabled = false;
        app.update_minimap_zoom_keys();
        assert_eq!(
            app.map.as_ref().unwrap().minimap_scale,
            before * ui::minimap::ZOOM_IN_MULTIPLIER
        );
    }

    /// W4-f46 dup fold: the style-1 alpha rows (`Player.cs:25099-25106`) step
    /// `Main.mapMinimapAlpha` ±0.015 per update while held
    /// (`cMapAlphaUp`/`cMapAlphaDown`, defaults `PageUp`/`PageDown`,
    /// `Main.cs:2237-2239`) with no tick-side clamp; the 0.01..1 clamp with
    /// write-back runs only in `Main.DrawMap` (`Main.cs:57039-57046`,
    /// `WorldMap::clamp_minimap_axis`). The g53 `a9774d2a` / e18 `249a0c1b`
    /// arms folded onto the union's `update_minimap_zoom_keys`; D17 closed.
    #[test]
    fn w4_f46_alpha_keys_step_the_minimap_alpha_with_the_clamp() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("alpha".into(), 260, 200);
        app.map = Some(map::WorldMap::new(&app.world));
        app.settings.map_enabled = true;
        app.map_style = 1;
        assert_eq!(app.map.as_ref().unwrap().minimap_alpha, 1.0, "`Main.cs:916`");
        // AlphaDown held: −0.015 per update.
        app.keys.insert(KeyCode::PageDown);
        app.update_minimap_zoom_keys();
        assert!((app.map.as_ref().unwrap().minimap_alpha - (1.0 - 0.015)).abs() < 1e-6);
        // Held: the tick keeps subtracting raw (no clamp in the tick).
        for _ in 0..200 {
            app.update_minimap_zoom_keys();
        }
        assert!(app.map.as_ref().unwrap().minimap_alpha < 0.01);
        // The DrawMap write-back floors it at 0.01 (`Main.cs:57039-57042`).
        app.map.as_mut().unwrap().clamp_minimap_axis();
        assert_eq!(app.map.as_ref().unwrap().minimap_alpha, 0.01);
        // AlphaUp: back up raw, then the DrawMap write-back caps at 1.
        app.keys.clear();
        app.keys.insert(KeyCode::PageUp);
        for _ in 0..200 {
            app.update_minimap_zoom_keys();
        }
        assert!(app.map.as_ref().unwrap().minimap_alpha > 1.0);
        app.map.as_mut().unwrap().clamp_minimap_axis();
        assert_eq!(app.map.as_ref().unwrap().minimap_alpha, 1.0);
        // The zoom rows are untouched by the alpha keys (no cross-step).
        assert_eq!(app.map.as_ref().unwrap().minimap_scale, 1.05);
    }

    /// a13-mod-04-1: `Main.cs:57031-57037` — `DrawMap` ASSIGNS the 0.2..3
    /// clamp back into `Main.mapMinimapScale` every drawn frame
    /// (`if (mapMinimapScale < 0.2) = 0.2; if (> 3) = 3;`), while the tick keys
    /// only multiply (`Player.cs:25091-25098`). The write-back lives on the
    /// draw path (`WorldMap::clamp_minimap_axis`).
    #[test]
    fn a13_mod_04_1_the_minimap_scale_saturates_at_the_csharp_bounds() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("zoomsat".into(), 260, 200);
        app.map = Some(map::WorldMap::new(&app.world));
        app.settings.map_enabled = true;
        app.map_style = 1;
        app.keys.insert(KeyCode::NumpadAdd);
        for _ in 0..200 {
            app.update_minimap_zoom_keys();
        }
        assert!(
            app.map.as_ref().unwrap().minimap_scale > 3.0,
            "the tick leaves the stored scale raw (`Player.cs:25091-25098`)"
        );
        app.map.as_mut().unwrap().clamp_minimap_axis();
        assert_eq!(
            app.map.as_ref().unwrap().minimap_scale,
            3.0,
            "`:57034-57037` caps the stored scale at 3"
        );
        app.keys.clear();
        app.keys.insert(KeyCode::NumpadSubtract);
        for _ in 0..200 {
            app.update_minimap_zoom_keys();
        }
        assert!(
            app.map.as_ref().unwrap().minimap_scale < 0.2,
            "the tick leaves the stored scale raw on the way down"
        );
        app.map.as_mut().unwrap().clamp_minimap_axis();
        assert_eq!(
            app.map.as_ref().unwrap().minimap_scale,
            0.2,
            "`:57031-57033` floors the stored scale at 0.2"
        );
    }

    /// W4-f46 dup fold: the style-2 arm (`Player.cs:25108-25126`) — held
    /// zoom rows scale `Main.mapOverlayScale` ×1.05/×0.95 (the FULLSCREEN
    /// pair, not the minimap's 1.025/0.975) and the alpha rows step
    /// `Main.mapOverlayAlpha` ±0.015 from the 0.35 seed (`Main.cs:920`),
    /// clamped `screen_w/world_w .. 16*RenderZoom` / 0.01..1
    /// (`Main.cs:57068-57084`). The overlay draw stays D18; the state rides.
    #[test]
    fn w4_f46_style_two_keys_step_the_overlay_scale_and_alpha() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("ovl".into(), 260, 200);
        app.map = Some(map::WorldMap::new(&app.world));
        app.settings.map_enabled = true;
        app.map_style = 2;
        assert_eq!(app.map.as_ref().unwrap().overlay_scale, 2.5, "`Main.cs:918`");
        assert_eq!(app.map.as_ref().unwrap().overlay_alpha, 0.35, "`:920`");
        // Park above the 1280/260 floor (~4.92) so the ×1.05/×0.95 steps
        // are observable (the draw-side floor clamp would eat the 2.5 seed
        // on this small fixture — `Main.cs:57068-57072`).
        app.map.as_mut().unwrap().overlay_scale = 8.0;
        app.keys.insert(KeyCode::NumpadAdd);
        app.update_minimap_zoom_keys();
        let m = app.map.as_ref().unwrap();
        assert!((m.overlay_scale - 8.0 * 1.05).abs() < 1e-6, "×1.05");
        assert_eq!(m.minimap_scale, 1.05, "the minimap axis stays put");
        app.keys.clear();
        app.keys.insert(KeyCode::NumpadSubtract);
        app.update_minimap_zoom_keys();
        assert!((app.map.as_ref().unwrap().overlay_scale - 8.0 * 1.05 * 0.95).abs() < 1e-6);
        // Alpha up from 0.35 (`:25118-25121`).
        app.keys.clear();
        app.keys.insert(KeyCode::PageUp);
        app.update_minimap_zoom_keys();
        assert!((app.map.as_ref().unwrap().overlay_alpha - (0.35 + 0.015)).abs() < 1e-6);
        // The scale ceiling: 16 * RenderZoom = 16 * quantized(ForcedMinimumZoom
        // * zoom) (`Main.cs:57073-57075` + `:63696-63700`; the
        // `SpriteViewMatrix.cs:98`, `:149-154` 1/128 quantization). Use a
        // non-grid zoom so the quantization is observable: 1.02 * 128 = 130.56
        // -> 131/128 -> cap 16.375 (not 16.32).
        app.zoom = 1.02;
        let (sw, sh) = app.screen_size();
        let raw_zoom = App::forced_minimum_zoom((sw, sh)) * app.zoom;
        let q = (raw_zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0);
        let cap = 16.0 * q;
        assert!((cap - 16.375).abs() < 1e-6, "1.02 -> 131/128 -> 16.375");
        app.keys.clear();
        app.keys.insert(KeyCode::NumpadAdd);
        for _ in 0..300 {
            app.update_minimap_zoom_keys();
        }
        assert_eq!(app.map.as_ref().unwrap().overlay_scale, cap);
        // Alpha down to the 0.01 floor (`:57077-57080`).
        app.keys.clear();
        app.keys.insert(KeyCode::PageDown);
        for _ in 0..300 {
            app.update_minimap_zoom_keys();
        }
        assert_eq!(app.map.as_ref().unwrap().overlay_alpha, 0.01);
    }
}

/// W4-g70: `GetPreferredBGStyleForPlayer`'s forest arm (`Main.cs:65940-66018`;
/// treeX arm `:66005-66016`) resolves the screen-centre column against
/// `Main.treeX`. Written, not run.
#[cfg(test)]
mod w4_g70_forest_style_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    #[test]
    fn the_tree_x_dividers_pick_the_forest_set() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world.tree_x = [100, 200, 300];
        // The port's camera is the view centre: `camera.x / 16` is the C#'s
        // `(screenPosition.X + screenWidth / 2) / 16` column.
        for (col, want) in [(99, 0), (100, 10), (199, 10), (200, 11), (299, 11), (300, 12), (900, 12)] {
            app.camera = Vec2::new(col as f32 * TILE_PX, 0.0);
            assert_eq!(app.preferred_bg_style(), want, "column {col}");
        }
    }

    #[test]
    fn the_reset_dividers_keep_every_column_on_set_zero() {
        // `WorldGen.ClearWorld` (`WorldGen.cs:7073-7075`): all three at maxTilesX.
        let mut app = flow_app(None, vec![], vec![]);
        let width = app.world.width;
        assert_eq!(app.world.tree_x, [width, width, width]);
        app.camera = Vec2::new((width - 1) as f32 * TILE_PX, 0.0);
        assert_eq!(app.preferred_bg_style(), 0);
    }

    #[test]
    fn a_biome_zone_wins_over_the_forest_dividers() {
        // The zone ladder runs first (`Main.cs:65944-66001`): a snow column
        // past treeX[2] still resolves 7, not 12.
        let mut app = flow_app(None, vec![], vec![]);
        app.world.tree_x = [100, 200, 300];
        app.camera = Vec2::new(900.0 * TILE_PX, 0.0);
        app.scene_metrics.zone_snow = true;
        assert_eq!(app.preferred_bg_style(), 7);
    }
}

/// AUDIT 4: the RenderZoom 1/128 snap (c2222-c2225) and the ZoneGlowshroom
/// background-style read (c2228/c2229).
#[cfg(test)]
mod audit4_render_zoom_bg_style_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// c2222-c2225: `Main.GameViewMatrix.RenderZoom` is `ZoomMatrix.M11`,
    /// built from `Utils.Round(_zoom / (1/128)) * (1/128)`
    /// (`SpriteViewMatrix.cs:98`/`:149-154`), and `SetZoom_MouseInWorld`
    /// divides by it (`PlayerInput.cs:2570`).
    #[test]
    fn render_zoom_and_mouse_world_snap_to_128ths() {
        let mut app = flow_app(None, vec![], vec![]);
        app.zoom = 1.02;
        app.last_draw_zoom = 1.02; // A09-0057: MouseInWorld reads the last draw's zoom
        let screen = Vec2::new(1280.0, 720.0); // ForcedMinimumZoom 1.0
        assert_eq!(app.render_zoom(screen), 131.0 / 128.0, "1.02 -> 131/128");
        app.camera = Vec2::new(100.0, 200.0);
        app.mouse_pos = Vec2::new(640.0 + 639.0, 360.0);
        // 639 / (131/128) = 624.36 -> +640 = 1264.36 -> int 1264.
        assert_eq!(app.mouse_world(screen), Vec2::new(724.0, 200.0));
        // A 2560x1440 backbuffer floors at 2560/1920; still 1/128-snapped.
        let big = Vec2::new(2560.0, 1440.0);
        let raw = App::forced_minimum_zoom((big.x, big.y));
        let want = (raw / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0);
        app.zoom = 1.0;
        assert_eq!(app.render_zoom(big), want);
    }

    /// c2228/c2229: `Main.cs:65963` reads `SceneMetrics.ZoneGlowshroom` (the
    /// dual-dungeons scan can clear it while the raw count stays above the
    /// threshold, `SceneMetrics.cs:716-724`), not `enough_tiles_for_glowing_mushroom()`.
    #[test]
    fn preferred_bg_style_reads_zone_glowshroom_not_the_raw_tile_count() {
        let mut app = flow_app(None, vec![], vec![]);
        // `flow_app`'s world is 8×8 with the reset dividers `tree_x = [8, 8, 8]`
        // (`WorldGen.ClearWorld`, `WorldGen.cs:7073-7075`), so the centre
        // column must sit left of `tree_x[0]` for the forest ladder's base set
        // 0 to answer (`Main.cs:66002-66016`).
        app.camera = Vec2::new(4.0 * TILE_PX, 0.0);
        app.scene_metrics.mushroom_tile_count = 500;
        assert!(app.scene_metrics.enough_tiles_for_glowing_mushroom());
        app.scene_metrics.zone_glowshroom = false;
        assert_eq!(app.preferred_bg_style(), 0, "raw count ignored, zone flag clears style 9");
        app.scene_metrics.zone_glowshroom = true;
        assert_eq!(app.preferred_bg_style(), 9);
    }
}

/// F092 — the AUDIT 3 fixed-behaviour witnesses for `app/mod.rs` (c0201,
/// c0202, c0203, c0207, c0208, c0212, c0214, c0216, c0221, c0228, c0231).
#[cfg(test)]
mod f092_audit3_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// c0201: `PlayerInput.MouseX = (int)(MouseInfo.X * RawMouseScale.X)`
    /// (`PlayerInput.cs:1426-1427`) is an int, then `SetZoom_UI`
    /// (`:2537-2539`) -> `SetZoom_Scaled(1f / Main.UIScale)` multiplies that
    /// int by the reciprocal and casts `(int)` (`:2579-2584`).
    #[test]
    fn c0201_hud_pointer_truncates_before_the_ui_scale() {
        assert_eq!(
            super::hud_scaled_pointer(Vec2::new(100.9, 50.9), 1.2),
            Vec2::new(83.0, 41.0),
            "100.9 truncates to 100 before 100 * (1/1.2) = 83.33 -> 83"
        );
        assert_eq!(
            super::hud_scaled_pointer(Vec2::new(72.0, 36.0), 1.2),
            Vec2::new(60.0, 30.0),
            "C# multiplies by 1/UIScale: 72 * (1f/1.2f) = 60"
        );
    }

    /// c0202: `DrawInterface_27_Inventory`'s `!playerInventory` arm sets
    /// `EquipPage = 0` (`Main.cs:46892-46893`) and skips `DrawPageIcons`.
    #[test]
    fn c0202_closed_inventory_resets_equip_page() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.equip_page_selected = crate::ui::inventory::EQUIP_PAGE_MISC;
        app.resolve_equip_page();
        assert_eq!(app.equip_page, crate::ui::inventory::EQUIP_PAGE_MISC);
        app.inventory_open = false;
        app.resolve_equip_page();
        assert_eq!(app.equip_page, 0, "closed inventory resets EquipPage");
        assert_eq!(
            app.equip_page_selected,
            crate::ui::inventory::EQUIP_PAGE_MISC,
            "EquipPageSelected persists"
        );
        app.inventory_open = true;
        app.resolve_equip_page();
        assert_eq!(app.equip_page, crate::ui::inventory::EQUIP_PAGE_MISC);
    }

    /// c0203: `if (!nPC.active || nPC.type != mouseNPCType)`
    /// (`Main.cs:46374`); the port's NPC active is `hp > 0`.
    #[test]
    fn c0203_dead_mouse_npc_downgrades_to_housing_query() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        let mut guide = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 80.0, 80.0, 1, 0.0);
        guide.hp = guide.max_hp;
        app.npcs.push(guide);
        app.mouse_npc_index = 0;
        app.mouse_npc_type = app.npcs[0].kind.net_id();
        app.refresh_mouse_npc();
        assert_eq!(app.mouse_npc_index, 0, "a live head stays");
        app.npcs[0].hp = 0;
        app.refresh_mouse_npc();
        assert_eq!(
            (app.mouse_npc_index, app.mouse_npc_type),
            (-1, 0),
            "a dead NPC downgrades to the housing query"
        );
    }

    /// c0207: the `gameMenu` music ladder reads the running job's resolved
    /// seed word (`WorldGen.cs:11141-11149`, `Main.cs:12719-12757`): a
    /// `WorldLoad` front over a REMIX|ZENITH|DRUNK job plays 70, the other
    /// ladder arms follow the job's flags (8/60/72), and the no-job loading
    /// screen's display booleans are the fallback.
    #[test]
    fn c0207_menu_music_carries_remix_and_zenith() {
        use tr_core::seeds::SeedFlags;
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(None, vec![], vec![]);
        let dir = std::env::temp_dir().join(format!("tr-f092-c0207-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let opts = tr_core::worldgen::GenOptions {
            name: "music".into(),
            width: 512,
            height: 512,
            seed: 7,
            flags: SeedFlags::from(SeedFlags::REMIX | SeedFlags::ZENITH | SeedFlags::DRUNK),
            ..Default::default()
        };
        let seed_text = opts.seed.to_string();
        let job = crate::app::worldgen_job::WorldGenJob::spawn(
            opts,
            dir.join("music.trwld"),
            ui::world_load::WorldLoadFlags::default(),
            false,
            false,
            seed_text,
        );
        app.world_gen_job = Some(job);
        app.enter_front(FrontScreen::WorldLoad(Box::new(
            ui::world_load::WorldLoadState::new(),
        )));
        app.update_menu_music();
        assert_eq!(
            app.music.cur_music, 70,
            "drunk + remix job -> 70 (Main.cs:12723-12727)"
        );
        app.world_gen_job.as_mut().unwrap().seed_flags = SeedFlags::from(SeedFlags::REMIX);
        app.update_menu_music();
        assert_eq!(app.music.cur_music, 8, "remix job -> 8 (Main.cs:12746-12748)");
        app.world_gen_job.as_mut().unwrap().seed_flags = SeedFlags::from(SeedFlags::DRUNK);
        app.update_menu_music();
        assert_eq!(
            app.music.cur_music, 60,
            "plain drunk job -> 60 (Main.cs:12741-12743)"
        );
        app.world_gen_job.as_mut().unwrap().seed_flags =
            SeedFlags::from(SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY);
        app.update_menu_music();
        assert_eq!(
            app.music.cur_music, 72,
            "drunk + anniversary job -> 72 (Main.cs:12729-12731)"
        );
        app.world_gen_job.as_mut().unwrap().seed_flags = SeedFlags::from(SeedFlags::ZENITH);
        app.update_menu_music();
        assert_eq!(app.music.cur_music, 51, "plain zenith job -> title 51");
        // Drain the worker so the test leaves no thread running.
        app.world_gen_job.as_ref().unwrap().queue_abort();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            app.update_world_load();
            if app.world_gen_job.is_none() {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "the worker must finish");
            std::thread::yield_now();
        }
        // No job: the loading screen's display booleans are the fallback.
        let mut state = ui::world_load::WorldLoadState::new();
        state.flags.drunk_world_gen = true;
        state.flags.not_the_bees = true;
        app.enter_front(FrontScreen::WorldLoad(Box::new(state)));
        app.update_menu_music();
        assert_eq!(
            app.music.cur_music, 86,
            "drunk + bees fallback -> 86 (Main.cs:12737-12739)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// c0208: `Main.cs:65727-65762` — the `gameMenu` background-style override
    /// and the 0.02f transition speed (the camera-order half is cross-file:
    /// `frame/world.rs`). A07-0044: the drunk-family tail keys on the
    /// generation-only `WorldGen` statics, so it rides the loading screen's
    /// generation flags, never the persisted `world.seeds`.
    #[test]
    fn c0208_game_menu_bg_style_override() {
        use tr_core::seeds::{MicroSeedFlags, SeedFlags};
        use ui::world_load::WorldLoadFlags;
        fn load_style(app: &mut App, flags: WorldLoadFlags) -> i32 {
            let mut state = ui::world_load::WorldLoadState::new();
            state.flags = flags;
            app.enter_front(FrontScreen::WorldLoad(Box::new(state)));
            app.update_bg_visibility();
            app.bg_style
        }
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], vec![]);
        app.world.day_time = true;
        // The startup instant counter (`Main.cs:816`) overrides the menu
        // speed/style for its first two frames (covered by the c2240 witness);
        // this test pins the pure gameMenu override.
        app.bg_instant = 0;
        app.bg_alpha_front = [0.0; 16];
        app.update_bg_visibility();
        assert_eq!(app.bg_style, 0, "daytime menu -> style 0");
        assert!(
            (app.bg_alpha_front[0] - 0.02).abs() < 1e-6,
            "menu speed 0.02f (`Main.cs:65729`)"
        );
        app.world.day_time = false;
        app.update_bg_visibility();
        assert_eq!(app.bg_style, 1, "night menu -> style 1");
        app.world.day_time = true;
        app.world.seeds = SeedFlags::from(SeedFlags::NOT_THE_BEES);
        app.update_bg_visibility();
        assert_eq!(app.bg_style, 3, "not-the-bees non-remix -> 3");
        app.world.seeds = SeedFlags::from(SeedFlags::NOT_THE_BEES | SeedFlags::REMIX);
        app.update_bg_visibility();
        assert_eq!(app.bg_style, 0, "remix cancels the bees style");
        // A07-0044: persisted DRUNK/vampirism outside generation leave the
        // block at the base arm (`WorldGen.drunkWorldGen` is false there).
        app.world.seeds = SeedFlags::from(SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY);
        app.world.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::VAMPIRISM);
        app.update_bg_visibility();
        assert_eq!(
            app.bg_style, 0,
            "persisted DRUNK does not override the menu bg"
        );
        // The loading screen's generation flags (no job -> display booleans).
        assert_eq!(
            load_style(
                &mut app,
                WorldLoadFlags {
                    drunk_world_gen: true,
                    ..Default::default()
                }
            ),
            9,
            "drunk generation -> 9"
        );
        assert_eq!(
            load_style(
                &mut app,
                WorldLoadFlags {
                    drunk_world_gen: true,
                    tenth_anniversary_world_gen: true,
                    ..Default::default()
                }
            ),
            6,
            "onlyShimmerOceanWorldsGeneration -> 6"
        );
        assert_eq!(
            load_style(
                &mut app,
                WorldLoadFlags {
                    drunk_world_gen: true,
                    tenth_anniversary_world_gen: true,
                    not_the_bees: true,
                    ..Default::default()
                }
            ),
            3,
            "drunk + WorldGen.notTheBees -> 3"
        );
        assert_eq!(
            load_style(&mut app, WorldLoadFlags::default()),
            0,
            "loading screen without generation flags -> base 0"
        );
    }

    /// A07-0044 / `Main.cs:65734-65761`: the drunk-family override checks the
    /// generation-only statics (`WorldGen.drunkWorldGen` + the shimmer getter
    /// over the WorldGen flags, `SecretSeed.InitializeSecretSeeds`'s
    /// `Main.vampireSeed`, `WorldGen.notTheBees`); the base arm stays on the
    /// persisted `notTheBeesWorld && !remixWorld` flags. Returns
    /// `(preferredBGStyleForPlayer, bgStyle)`.
    #[test]
    fn a07_0044_menu_drunk_bg_override_only_from_generation_flags() {
        use tr_core::seeds::SeedFlags;
        let s = |bits: u16| SeedFlags::from(bits);
        let drunk = s(SeedFlags::DRUNK);
        let drunk_tenth = s(SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY);
        // No generation (`gen` empty): even persisted DRUNK/vampire stays base.
        assert_eq!(App::menu_bg_style(true, drunk_tenth, s(0), true), (0, 0));
        assert_eq!(App::menu_bg_style(false, drunk, s(0), true), (1, 1));
        assert_eq!(
            App::menu_bg_style(true, s(SeedFlags::NOT_THE_BEES), s(0), true),
            (3, 3)
        );
        assert_eq!(
            App::menu_bg_style(
                true,
                s(SeedFlags::NOT_THE_BEES | SeedFlags::REMIX),
                s(0),
                true
            ),
            (0, 0)
        );
        // During generation the WorldGen statics decide the drawn style; the
        // preferred style stays on the base arm (`Main.cs:65742` before 65743).
        assert_eq!(App::menu_bg_style(true, s(0), drunk, false), (0, 9));
        assert_eq!(
            App::menu_bg_style(false, drunk, drunk, false),
            (1, 9),
            "drunk override beats night; preferred stays 1"
        );
        assert_eq!(App::menu_bg_style(true, s(0), drunk_tenth, false), (0, 6));
        assert_eq!(
            App::menu_bg_style(
                true,
                s(0),
                s(SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY | SeedFlags::REMIX),
                false
            ),
            (0, 9),
            "remix blocks shimmer ocean -> drunk 9"
        );
        assert_eq!(
            App::menu_bg_style(
                true,
                s(0),
                s(SeedFlags::DRUNK | SeedFlags::TENTH_ANNIVERSARY | SeedFlags::ZENITH),
                false
            ),
            (0, 9),
            "everything/zenith blocks shimmer ocean"
        );
        assert_eq!(
            App::menu_bg_style(true, s(0), drunk, true),
            (0, 8),
            "vampireSeed -> 8"
        );
        assert_eq!(
            App::menu_bg_style(
                true,
                s(0),
                s(SeedFlags::DRUNK | SeedFlags::NOT_THE_BEES),
                false
            ),
            (0, 3),
            "drunk + WorldGen.notTheBees -> 3"
        );
        assert_eq!(
            App::menu_bg_style(true, s(SeedFlags::NOT_THE_BEES), drunk, false),
            (3, 9),
            "drunk generation overrides the persisted bees base 3"
        );
    }

    /// Audit 4 c2231/c2240: `Main.cs:65763-65768` runs the
    /// `instantBGTransitionCounter > 0` arm unconditionally AFTER the
    /// `gameMenu` block: while the menu is open the counter still drains,
    /// `bgStyle` adopts `preferredBGStyleForPlayer` (undoing the drunk
    /// override) and the transition speed is 1f, not 0.02f.
    #[test]
    fn c2240_menu_instant_counter_drains_and_overrides_the_menu_style() {
        // A07-0044: the drunk override is driven by generation flags, i.e. the
        // loading screen's `WorldLoadFlags` (`WorldGen.drunkWorldGen`).
        let mut state = ui::world_load::WorldLoadState::new();
        state.flags.drunk_world_gen = true;
        let mut app = flow_app(
            Some(FrontScreen::WorldLoad(Box::new(state))),
            vec![],
            vec![],
        );
        app.world.day_time = true;
        app.bg_alpha_front = [0.0; 16];
        app.bg_alpha_far = [0.0; 16];
        assert_eq!(app.bg_instant, 2, "Main.cs:816");
        app.update_bg_visibility();
        assert_eq!(app.bg_style, 0, "instant arm restores preferred (0), not drunk 9");
        assert_eq!(app.bg_instant, 1, "counter drains while the menu is open");
        assert!(
            (app.bg_alpha_front[0] - 1.0).abs() < 1e-6,
            "instant arm speed 1f overrides the menu 0.02f"
        );
        app.update_bg_visibility();
        assert_eq!(app.bg_instant, 0, "second menu frame spends the last tick");
        assert_eq!(app.bg_style, 0, "instant arm still adopts preferred on tick 2");
        app.update_bg_visibility();
        assert_eq!(app.bg_style, 9, "drunk menu style once the counter is spent");
        assert!(
            (app.bg_alpha_front[9] - 0.02).abs() < 1e-6,
            "menu speed 0.02f after the counter is spent"
        );
    }

    /// c0212: `over_ui_hud_slot` reads the shared `mouse_interface_now`
    /// surfaces — the housing strip (`Main.cs:43148-43155`) is outside both
    /// the grid rect and the slot cells yet blocks the cursor drop
    /// (`Player.cs:5142`).
    #[test]
    fn c0212_housing_strip_claims_mouse_interface() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.equip_page = 1;
        let (sw, sh) = app.hud_screen_size();
        let top = ui::inventory::equip_page_base_y(
            sh,
            app.main_m_h(),
            ui::inventory::ExtraAccessoryShow::of(app.player.as_ref()),
        );
        app.mouse_pos = Vec2::new(sw - 92.0 + 10.0, top + 10.0);
        assert!(app.slot_at_mouse().is_none(), "not an inventory slot");
        assert!(
            app.over_ui_hud_slot(),
            "housing strip blocks the right-click drop"
        );
    }

    /// c0214: `ShouldTeamSelectDraw` = `ShouldPVPDraw` or
    /// `teamBasedSpawnsSeed` (`Main.cs:3123-3133`).
    #[test]
    fn c0214_team_select_draw_follows_team_based_spawns_seed() {
        let mut app = flow_app(None, vec![], vec![]);
        app.pvp_icons_forced = false;
        assert!(!app.is_client());
        assert!(!app.pvp_icon_state().team_select_draw);
        app.world
            .micro_seeds
            .insert(tr_core::seeds::MicroSeedFlags::TEAM_BASED_SPAWNS);
        assert!(
            app.pvp_icon_state().team_select_draw,
            "teamBasedSpawnsSeed alone draws the team cells"
        );
    }

    fn submit_seed_text(app: &mut App, text: &str) {
        let back = app.front.take();
        app.open_keyboard_with_tail(
            ui::keyboard::Request {
                label: ui::keyboard::enter_seed(),
                initial: String::new(),
                allow_empty: true,
                max_length: i32::MAX as usize,
                context: ui::keyboard::Context::Text,
            },
            back,
            KeyboardTail::WorldSeed,
        );
        for c in text.chars() {
            app.keyboard_character(c);
        }
        app.keyboard_submit();
    }

    /// c0216: `OnFinishedSettingSeed` (`UIWorldCreation.cs:840-892`) enables
    /// a secret seed only while `!secretSeed.Enabled`, matching by the
    /// normalised seed identity, and `ClearSeedText()` (`:891`, `:517-522`)
    /// runs for every valid secret input.
    #[test]
    fn c0216_secret_seed_resubmit_dedupes_by_id_and_always_clears() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut app = flow_app(
            Some(FrontScreen::WorldCreation(
                ui::world_creation::NewWorldDraft::new(0, 0),
            )),
            vec![],
            vec![],
        );
        app.audio.insert_test_cue("menu_accept");
        let style = crate::audio::menu_accept_style();
        submit_seed_text(&mut app, "pumpkinseason");
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the creator returns");
        };
        assert_eq!(draft.secret_texts, ["pumpkinseason"], "newly enabled seed joins");
        assert!(
            draft.seed.is_empty(),
            "ClearSeedText blanks the box (`UIWorldCreation.cs:891`)"
        );
        assert!(!draft.is_special_seed_text, "ClearSeedText clears _isSpecialSeedText");
        assert_eq!(app.audio.tracked_count_for(&style), 1, "Enable plays the cue once");
        // Re-submit with a different spelling: the normalised id is the same
        // (`TryGet`), so `!secretSeed.Enabled` skips add + sound.
        submit_seed_text(&mut app, "Pumpkin Season");
        let Some(FrontScreen::WorldCreation(draft)) = app.front.as_ref() else {
            panic!("the creator returns");
        };
        assert_eq!(
            draft.secret_texts, ["pumpkinseason"],
            "no duplicate entry by raw text"
        );
        assert!(
            draft.seed.is_empty(),
            "ClearSeedText still runs for an already-enabled seed"
        );
        assert_eq!(app.audio.tracked_count_for(&style), 1, "no second enable cue");
        assert!(
            draft.finish_seed_text("W").starts_with("pumpkinseason|"),
            "the joined seed keeps the enabled entry, not the retyped text"
        );
    }

    /// c0221: the `.trwld` gate is case-insensitive (`is_native_trwld`), and
    /// a played character whose per-character sidecar is missing does not
    /// inherit the world-adjacent `.trplayer` (C# keeps the whole player
    /// state in the `.plr`, `Player.cs:55943-55950`, `:55440-55471`).
    #[test]
    fn c0221_uppercase_trwld_restores_sidecar_and_played_plr_ignores_world_sidecar() {
        assert!(is_native_trwld(std::path::Path::new("Worlds/Upper.TRWLD")));
        assert!(!is_native_trwld(std::path::Path::new("Worlds/Retail.wld")));
        let dir = crate::test_world_helpers::test_scratch("f092-c0221");
        std::fs::create_dir_all(&dir).unwrap();

        // File-less session with an uppercase extension: the sidecar restores.
        let world_path = dir.join("Upper.TRWLD");
        let mut world = World::new("upper".into(), 200, 300);
        world.world_surface = 200.0;
        world.rock_layer = 240.0;
        world.seed = 42;
        world.compute_column_surface();
        let mut p = crate::player::Player::spawn(&world);
        p.hp = 55;
        crate::persist::save(
            &world_path,
            &p,
            [(0, 0); 50],
            0,
            [0; 3],
            &[0; 10],
            &[],
            0,
        )
        .unwrap();
        let app = App::new(
            settings::Settings::default(),
            world,
            WorldSections::native(save::WorldSide::default()),
            world_path,
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        assert_eq!(
            app.player.as_ref().unwrap().hp,
            55,
            "uppercase .TRWLD still restores the sidecar"
        );

        // Played character + world-adjacent sidecar: no leak.
        let dir2 = dir.join("played");
        std::fs::create_dir_all(&dir2).unwrap();
        let plr = dir2.join("Hero.plr");
        let file = crate::player_file::PlayerFileWrite {
            name: "Hero".into(),
            life: 300,
            life_max: 300,
            ..Default::default()
        };
        crate::player_file::write_player_file(&plr, &file).unwrap();
        let world2_path = dir2.join("World.trwld");
        let mut world2 = World::new("played".into(), 200, 300);
        world2.world_surface = 200.0;
        world2.rock_layer = 240.0;
        world2.seed = 42;
        world2.compute_column_surface();
        let mut p2 = crate::player::Player::spawn(&world2);
        p2.hp = 55;
        crate::persist::save(
            &world2_path,
            &p2,
            [(0, 0); 50],
            999,
            [0; 3],
            &[0; 10],
            &[],
            0,
        )
        .unwrap();
        let app2 = App::new(
            settings::Settings::default(),
            world2,
            WorldSections::native(save::WorldSide::default()),
            world2_path,
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            Some(plr.clone()),
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        let live = app2.player.as_ref().unwrap();
        assert_eq!(
            live.hp, 300,
            "the played .plr keeps its life; the world-adjacent sidecar is not read"
        );
        assert_eq!(
            app2.coins, 0,
            "coins from the world-adjacent sidecar do not leak"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    fn slime_load_app(dir: &std::path::Path, name: &str, seeds: tr_core::seeds::SeedFlags) -> App {
        let mut world = World::new("slime".into(), 32, 300);
        world.world_surface = 200.0;
        world.rock_layer = 240.0;
        world.seed = 42;
        world.compute_column_surface();
        world.seeds = seeds;
        world.slime_rain_time = 30_000.0;
        App::new(
            settings::Settings::default(),
            world,
            WorldSections::native(save::WorldSide::default()),
            dir.join(name),
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        )
    }

    /// c0228: `StartSlimeRain`'s early returns (`Main.cs:66580-66583`,
    /// `:66597-66600`) skip `SkyManager.Instance.Activate("Slime")`
    /// (`:66609`).
    #[test]
    fn c0228_slime_sky_activates_only_when_start_slime_rain_started() {
        use tr_core::seeds::SeedFlags;
        let dir = crate::test_world_helpers::test_scratch("f092-c0228");
        std::fs::create_dir_all(&dir).unwrap();
        let remix = slime_load_app(&dir, "remix.trwld", SeedFlags::from(SeedFlags::REMIX));
        assert!(
            !remix.slime_sky.is_active(),
            "remix load must not activate the slime sky"
        );
        let plain = slime_load_app(&dir, "plain.trwld", SeedFlags::none());
        assert!(plain.world.slime_rain, "the load tail started the rain");
        assert!(
            plain.slime_sky.is_active(),
            "a started rain activates the slime sky"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }
}

/// Test-only runtime call-order log (c2417): witnesses c0211/c0220 observe
/// the order `do_update_while_paused`/`swap_world` actually ran their steps
/// instead of substring-searching this source file.
#[cfg(test)]
mod order_witness {
    use std::cell::RefCell;

    thread_local! {
        static LOG: RefCell<Vec<&'static str>> = RefCell::new(Vec::new());
    }

    pub(super) fn push(tag: &'static str) {
        LOG.with(|log| log.borrow_mut().push(tag));
    }

    pub(super) fn take() -> Vec<&'static str> {
        LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
    }
}

/// Audit 3 F212 tests (c0205-c0220).
#[cfg(test)]
mod f212_audit3_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    fn reforge_ready_app() -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.coins = 100_000;
        app.shop_npc = None;
        app.inventory_open = true;
        app.in_reforge_menu = true;
        // A09-0063: the C# reforge gate closes on `talkNPC == -1`
        // (`Main.cs:42667`); an open menu holds a live talk latch.
        app.talk_npc = Some(0);
        app.reforge_slot = ItemSlot {
            kind: 1, // the Iron Pickaxe
            name: "Iron Pickaxe",
            count: 1,
            prefix: 0,
        };
        app
    }

    /// c0205: `Main.UpdateViewZoomKeys` reads `Triggers.Current.ViewZoomIn/Out`
    /// (`Main.cs:17081-17088`), resolved from the active profile's Keyboard
    /// binds (default `OemPlus`/`OemMinus`, `PlayerInput.cs:2088-2127`), and
    /// skips while `inFancyUI` — which `IngameFancyUI.OpenKeybinds` sets
    /// (`IngameFancyUI.cs:59-62`; the port's `controls_open` panel).
    #[test]
    fn c0205_view_zoom_keys_resolve_the_profile_binds_and_controls_gate() {
        let mut app = flow_app(None, vec![], vec![]);
        app.zoom = 1.0;
        app.keys.insert(KeyCode::Equal); // `key_name` -> "OemPlus"
        app.update_view_zoom_keys();
        assert!((app.zoom - 1.02).abs() < 1e-6, "default ViewZoomIn OemPlus");
        app.keys.clear();
        app.keys.insert(KeyCode::Minus); // `key_name` -> "OemMinus"
        app.update_view_zoom_keys();
        assert!((app.zoom - 1.0).abs() < 1e-6, "default ViewZoomOut OemMinus");
        // Rebind `ViewZoomIn` in the active profile: the old key goes dead and
        // the new key fires.
        app.ingame_options
            .controls
            .registry
            .current_mut()
            .input_modes[0]
            .insert("ViewZoomIn".into(), vec!["PageUp".into()]);
        app.keys.clear();
        app.keys.insert(KeyCode::Equal);
        app.update_view_zoom_keys();
        assert!((app.zoom - 1.0).abs() < 1e-6, "Equal is free after the rebind");
        app.keys.clear();
        app.keys.insert(KeyCode::PageUp);
        app.update_view_zoom_keys();
        assert!((app.zoom - 1.02).abs() < 1e-6, "the profile ViewZoomIn moved");
        // The Keybinds panel is the port's `inFancyUI` state.
        app.ingame_options.controls_open = true;
        app.update_view_zoom_keys();
        assert!((app.zoom - 1.02).abs() < 1e-6, "controls_open suppresses the zoom keys");
    }

    /// c0206: `PlayerInput.SetZoom_MouseInWorld` stores `Main.mouseX/Y` as
    /// `(int)(screen/2 + (int(_originalMouse) - screen/2) / RenderZoom)`
    /// (`PlayerInput.cs:2566-2573`); `_originalMouse` is already an int
    /// (`:938-939`, `:1426-1427`), and `Main.MouseWorld` adds `screenPosition`
    /// (`Main.cs:2950`).
    #[test]
    fn c0206_mouse_world_truncates_the_zoomed_offset_to_int() {
        let mut app = flow_app(None, vec![], vec![]);
        app.camera = Vec2::new(100.0, 200.0);
        app.zoom = 1.0;
        app.last_draw_zoom = 1.0;
        let screen = Vec2::new(1280.0, 720.0); // ForcedMinimumZoom stays 1.0
        app.mouse_pos = Vec2::new(640.0 + 10.7, 360.0 + 5.4);
        // The pointer truncates first: (650.7, 365.4) -> (650, 365); at zoom 1
        // vector6 = (640, 360) + (10, 5) = (650, 365);
        // screenPosition + that = (100 - 640 + 650, 200 - 360 + 365).
        assert_eq!(app.mouse_world(screen), Vec2::new(110.0, 205.0));
        // zoom 1.5 (RenderZoom 1.5): (650, 365) - (640, 360) = (10, 5);
        // / 1.5 = (6.67, 3.33) -> (646.67, 363.33) -> int (646, 363).
        // Dividing the fractional pointer first would give 647.
        app.zoom = 1.5;
        app.last_draw_zoom = 1.5; // A09-0057: the update pass uses the last draw's zoom
        assert_eq!(app.mouse_world(screen), Vec2::new(106.0, 203.0));
    }

    /// c0209: `PopupText.NewText` returns -1 only for `Main.netMode == 2`
    /// (`PopupText.cs:204-207`), which in C# is the dedicated server
    /// (`Main.cs:6734-6737` `dedServ`); the Host & Play game process is a
    /// netMode 1 client (`Main.cs:53415` StartTcpClient -> `Netplay.cs:707`),
    /// so the listen-server Host spawns the reveal popup like single-player.
    #[test]
    fn c0209_reforge_reveal_popup_spawns_on_the_host() {
        let mut sp = reforge_ready_app();
        sp.reforge_click();
        assert!(
            sp.popup_texts.texts.iter().any(|t| t.active),
            "single-player spawns the reveal popup"
        );
        let mut host = reforge_ready_app();
        host.net = NetRole::Host(
            crate::net::Server::start(0, String::new()).expect("ephemeral bind"),
        );
        host.reforge_click();
        assert_ne!(host.reforge_slot.prefix, 0, "the roll still ran");
        assert!(
            host.popup_texts.texts.iter().any(|t| t.active),
            "the Host & Play game is netMode 1, not the dedicated server"
        );
    }

    /// c0210: `Main.cs:42652-42666` runs the reforge scale/cooldown step from
    /// the PREVIOUS frame's `mouseReforge`, before the force-close gate and
    /// regardless of `reforgeItem.type > 0`; the hover latch updates later
    /// (`:42735-42760`). The flow.rs witness
    /// `the_reforge_hover_scale_and_unhovered_cooldown_clear` already pins the
    /// same two-frame order (the latch-arm frame does not ramp; the next frame
    /// `+0.02`).
    #[test]
    fn c0210_reforge_scale_and_cooldown_use_the_previous_frame_hover() {
        let mut app = reforge_ready_app();
        app.reforge_scale = 0.8;
        app.reforge_cooldown = 30;
        // Frame 1: previous latch false, unhovered -> cooldown cleared, scale 0.8.
        app.mouse_pos = Vec2::new(500.0, 500.0);
        app.update_reforge_menu();
        assert!(!app.mouse_reforge);
        assert_eq!(app.reforge_cooldown, 0, "the unhovered button clears it");
        assert_eq!(app.reforge_scale, 0.8);
        // Frame 2: hovered. The latch arms, but this frame's scale/cooldown step
        // still read the previous false latch (no ramp; cooldown cleared).
        app.mouse_pos = Vec2::new(120.0, 310.0);
        app.reforge_cooldown = 30;
        app.update_reforge_menu();
        assert!(app.mouse_reforge, "the hover latch armed from the hit box");
        assert_eq!(app.reforge_cooldown, 0, "frame 2 still reads prev=false");
        assert_eq!(app.reforge_scale, 0.8, "no ramp on the latch-arm frame");
        // Frame 3: previous latch true -> scale ramps, cooldown kept.
        app.reforge_cooldown = 30;
        app.update_reforge_menu();
        assert!((app.reforge_scale - 0.82).abs() < 1e-6, "+0.02 toward 1");
        assert_eq!(app.reforge_cooldown, 30, "hovered keeps the cooldown");
        // Empty slot: the scale/cooldown step still runs from the stored latch
        // and the latch itself is left untouched (`:42761-42765`).
        app.reforge_slot = EMPTY_SLOT;
        app.reforge_scale = 0.8;
        app.reforge_cooldown = 30;
        app.mouse_reforge = true;
        app.update_reforge_menu();
        assert!(
            (app.reforge_scale - 0.82).abs() < 1e-6,
            "empty slot still ramps on the previous latch"
        );
        assert_eq!(app.reforge_cooldown, 30, "hovered prev latch keeps the cooldown");
        assert!(app.mouse_reforge, "empty slot leaves the latch untouched");
    }

    /// c2254/c2255: the C# force-close (`Main.cs:42667-42671`) never clears
    /// `Main.mouseReforge` — the static latch survives the reforge menu close.
    #[test]
    fn c2254_force_close_keeps_the_mouse_reforge_latch() {
        let mut app = reforge_ready_app();
        app.mouse_reforge = true;
        app.shop_npc = Some(0);
        app.update_reforge_menu();
        assert!(!app.in_reforge_menu, "npcShop != 0 force-closes the menu");
        assert!(
            app.mouse_reforge,
            "force-close leaves the latch untouched (Main.cs:42667-42671)"
        );
    }

    /// c22995: `Main.cs:42735` — `num64` carries `!PlayerInput.IgnoreMouseInterface`
    /// (`PlayerInput.cs:406-413`: item in use/reuse and not paused), so while
    /// the player swings the pointer on the hammer button neither re-arms the
    /// hover latch nor replays sound 12; a paused frame clears the ignore.
    #[test]
    fn c22995_reforge_hover_latch_respects_ignore_mouse_interface() {
        let mut app = reforge_ready_app();
        app.mouse_pos = Vec2::new(120.0, 310.0);
        app.swing = 1.0;
        app.game_paused = false;
        app.mouse_reforge = false;
        app.update_reforge_menu();
        assert!(!app.mouse_reforge, "IgnoreMouseInterface suppresses the hover latch");
        app.game_paused = true;
        app.update_reforge_menu();
        assert!(app.mouse_reforge, "a paused frame clears IgnoreMouseInterface");
    }

    /// c2264: `Main.cs:17682-17684` — a paused frame recomputes the tile
    /// target from the raw cursor cell and runs `LookForTileInteractions`.
    #[test]
    fn c2264_paused_update_recomputes_the_tile_target() {
        let mut app = flow_app(None, vec![], vec![]);
        app.mouse_pos = Vec2::new(160.0, 160.0);
        let (sw, sh) = app.screen_size();
        let wp = app.mouse_world(Vec2::new(sw, sh));
        app.do_update_while_paused();
        assert_eq!(
            app.edit_target,
            Some(((wp.x / 16.0) as i32, (wp.y / 16.0) as i32)),
            "the paused frame writes the raw cursor cell (Main.cs:17682-17683)"
        );
    }

    /// c0211: `Main.cs:17643-17648` (`playerInventory` -> `dropItemCheck`)
    /// precedes `Main.cs:17685` (`ChestChangeEvents`). The paused frame's
    /// test-only order log witnesses the runtime call order.
    #[test]
    fn c0211_paused_update_runs_the_drop_before_chest_change_events() {
        // Both halves fire on a paused frame, dropItemCheck before ChestChangeEvents.
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = Player::spawn(&app.world);
        p.chest = 0;
        p.last_chest = -1;
        app.player = Some(p);
        app.inventory_open = true;
        // `Main.chest[chest] != null` is part of the open edge
        // (`Player.cs:29004-29010`): slot 0 needs a live chest entry.
        app.world_chests
            .push(crate::chest::WorldChest::default());
        let _ = super::order_witness::take();
        app.do_update_while_paused();
        assert_eq!(
            super::order_witness::take(),
            vec!["drop_item_check", "chest_change_events"],
            "the playerInventory block precedes ChestChangeEvents (Main.cs:17647 vs :17685)"
        );
        assert!(app.slot_glow.force_clear_chest, "the chest open edge fired");
        assert_eq!(app.player.as_ref().unwrap().last_chest, 0);
    }

    /// c0213 (+ c2266/c2267/c2268): `WorldFile.LoadWorld` runs `checkXMas`/
    /// `checkHalloween` at the head (`IO/WorldFile.cs:655-656`) with the
    /// previous world's force statics, then `clearWorld` zeroes them
    /// (`WorldGen.cs:6924-6927`), `LoadWorldFlags` reads the saved pair
    /// (`:2360-2361`, `:2490-2491`) and `WorldLoaded` re-runs the pair
    /// (`WorldGen.cs:3260-3261`, `:6869` via `Player.Hooks.EnterWorld`), so
    /// world entry resolves the date OR this world's force flags.
    #[test]
    fn c0213_world_entry_season_flags_ignore_the_unread_endless_seeds() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut flags = tr_core::seeds::MicroSeedFlags::none();
        flags.insert(tr_core::seeds::MicroSeedFlags::ENDLESS_CHRISTMAS);
        flags.insert(tr_core::seeds::MicroSeedFlags::ENDLESS_HALLOWEEN);
        app.world.micro_seeds = flags;
        app.world.xmas = false;
        app.world.halloween = false;
        app.enter_loaded_world();
        let (month, day) = tr_core::season::now_month_day();
        assert_eq!(
            app.world.xmas,
            tr_core::season::check_xmas(month, day, false, true),
            "WorldLoaded's checkXMas reads the loaded forceXMasForever (WorldGen.cs:3261)"
        );
        assert_eq!(
            app.world.halloween,
            tr_core::season::check_halloween(month, day, false, true),
            "WorldLoaded's checkHalloween reads the loaded forceHalloweenForever (WorldGen.cs:3260)"
        );
        assert!(
            app.world.xmas && app.world.halloween,
            "the endless seeds force both seasons at world entry"
        );
        assert!(
            app.world
                .micro_seeds
                .contains(tr_core::seeds::MicroSeedFlags::ENDLESS_CHRISTMAS),
            "the seed stays on the world for the dawn re-derive"
        );
        // The saved `force*ForToday` pair rides the same derive.
        app.world.micro_seeds = tr_core::seeds::MicroSeedFlags::none();
        app.world.force_xmas_for_today = true;
        app.world.force_halloween_for_today = true;
        app.enter_loaded_world();
        assert_eq!(
            app.world.xmas,
            tr_core::season::check_xmas(month, day, true, false),
            "WorldLoaded's checkXMas reads the saved forceXMasForToday (:2361)"
        );
        assert_eq!(
            app.world.halloween,
            tr_core::season::check_halloween(month, day, true, false),
            "WorldLoaded's checkHalloween reads the saved forceHalloweenForToday (:2360)"
        );
    }

    /// c0215: `RenameWorldCallBack` skips the callback on `loadFailed`
    /// (`WorldGen.cs:6681-6689`), so the callback's sound 10
    /// (`IO/WorldFileData.cs:473-479`) does not play.
    #[test]
    fn c0215_failed_world_rename_skips_the_callback_cue() {
        let dir = crate::test_world_helpers::test_scratch("f212-world-rename");
        std::fs::create_dir_all(&dir).unwrap();
        let mut entry = ui::save_list::WorldEntry::default();
        entry.name = "W1".into();
        entry.valid = true;
        entry.path = Some(dir.join("missing.trwld")); // unreadable -> rename fails
        let request = ui::keyboard::Request {
            label: ui::keyboard::enter_world_name(),
            initial: "W1".into(),
            allow_empty: true,
            max_length: 27,
            context: ui::keyboard::Context::Text,
        };
        let state = ui::keyboard::KeyboardState::new(&request);
        let mut app = flow_app(
            Some(FrontScreen::Keyboard(Box::new(KeyboardSession {
                request,
                state,
                back: Some(FrontScreen::WorldSelect),
                tail: KeyboardTail::WorldRename,
                rename_index: Some(0),
                text_tint: [1.0; 4],
            }))),
            vec![],
            vec![entry],
        );
        app.keyboard_character('Z');
        let before = app.audio.played_count();
        app.keyboard_submit();
        assert_eq!(
            app.front,
            Some(FrontScreen::WorldSelect),
            "the world select still reopens"
        );
        assert!(
            app.front_hint
                .as_deref()
                .is_some_and(|h| h.contains("renaming failed")),
            "the failed write sets the notice"
        );
        assert_eq!(
            app.audio.played_count(),
            before + 1,
            "only InternalSubmit's 10; the callback's 10 is skipped on loadFailed (WorldGen.cs:6681-6688)"
        );
        assert!(
            app.newly_generated_world.is_none(),
            "no RenameWorldCallBack stamp on a failed rename"
        );
        crate::test_world_helpers::remove_scratch(&dir);
    }

    /// c0217: `SecretSeedsTracker.AddSeedToTrack` stores
    /// `seed.TextThatWasUsedToUnlock` (`SecretSeedsTracker.cs:51`), set by
    /// `CheckInputForSecretSeed` as `Regex.Replace(worldSeed, "[^a-zA-Z0-9 ]+", "")`
    /// (`WorldGen.cs:505-506`).
    #[test]
    fn c0217_secret_seed_tracker_stores_the_sanitized_unlock_text() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        assert_eq!(
            super::secret_seed_unlock_text("Pumpkin Season!"),
            "Pumpkin Season"
        );
        let mut app = flow_app(
            Some(FrontScreen::WorldCreation(
                ui::world_creation::NewWorldDraft::new(0, 0),
            )),
            vec![],
            vec![],
        );
        app.audio.insert_test_cue("menu_accept");
        let back = app.front.take();
        app.open_keyboard_with_tail(
            ui::keyboard::Request {
                label: ui::keyboard::enter_seed(),
                initial: String::new(),
                allow_empty: true,
                max_length: i32::MAX as usize,
                context: ui::keyboard::Context::Text,
            },
            back,
            KeyboardTail::WorldSeed,
        );
        for c in "Pumpkin Season!".chars() {
            app.keyboard_character(c);
        }
        app.keyboard_submit();
        assert_eq!(
            app.settings.secret_seeds,
            ["Pumpkin Season"],
            "AddSeedToTrack stores TextThatWasUsedToUnlock (WorldGen.cs:505-506)"
        );
    }

    /// c0218: `UISearchBar.SetContents` is a no-op on a same-string write
    /// (`UISearchBar.cs:69`), so `OnContentsChanged` (`:84-87`) — and the
    /// bestiary's `DeselectEntryButton` (`UIBestiaryTest.cs:342`) — does not
    /// run for Backspace on an empty box.
    #[test]
    fn c0218_empty_bestiary_backspace_keeps_the_selected_entry() {
        let mut app = flow_app(None, vec![], vec![]);
        app.bestiary_open = true;
        app.bestiary_ui.search.bar.is_writing_text = true;
        // The first DrawSelf frame lands `SetContents("")` (`UISearchBar.cs:165`):
        // it fires once while C# `actualContents` is still null, then settles at "".
        assert!(app.bestiary_ui.search.set_contents("", false));
        app.bestiary_selected = Some(5);
        app.bestiary_search_backspace();
        assert_eq!(
            app.bestiary_selected,
            Some(5),
            "SetContents('') is a no-op: no OnContentsChanged, no deselect"
        );
        assert_eq!(app.bestiary_ui.search.bar.actual_contents, "");
        // A real backspace still rebuilds and deselects.
        app.bestiary_ui.search.bar.actual_contents = "ab".into();
        app.bestiary_ui.search.search_string = "ab".into();
        app.bestiary_search_backspace();
        assert_eq!(app.bestiary_ui.search.search_string, "a");
        assert_eq!(app.bestiary_selected, None, "a changed query clears the selection");
    }

    /// c0219: `UIVirtualKeyboard.DrawSelf:834-838` sends the chest rename's
    /// Enter straight to `ChestUI.RenameChestSubmit` + `IngameFancyUI.Close`,
    /// bypassing `InternalSubmit` (`:1074-1079`'s sound 10).
    #[test]
    fn c0219_chest_rename_enter_skips_the_internal_submit_cue() {
        let request = ui::keyboard::Request {
            label: ui::keyboard::enter_new_name(),
            initial: String::new(),
            allow_empty: false,
            max_length: 20,
            context: ui::keyboard::Context::Chest,
        };
        let state = ui::keyboard::KeyboardState::new(&request);
        let mut app = flow_app(
            Some(FrontScreen::Keyboard(Box::new(KeyboardSession {
                request,
                state,
                back: None,
                tail: KeyboardTail::ChestRename,
                rename_index: None,
                text_tint: [1.0; 4],
            }))),
            vec![],
            vec![],
        );
        for c in "Renamed".chars() {
            app.keyboard_character(c);
        }
        let before = app.audio.played_count();
        app.keyboard_enter();
        assert_eq!(app.front, None, "Enter closes the chest rename");
        assert_eq!(
            app.audio.played_count(),
            before + 2,
            "RenameChestSubmit's sound 12 (ChestUI.cs:838) then IngameFancyUI.Close()'s sound 11 (UIVirtualKeyboard.cs:834-838, IngameFancyUI.cs:165-168); InternalSubmit's 10 is bypassed"
        );
        assert!(
            app.inventory_open,
            "Close() sets Main.playerInventory = true for KeyboardContext == 2 (IngameFancyUI.cs:172-184)"
        );
    }

    /// c0220 (+ c2281): `swap_world` has no dead clear/reset on the old `App`
    /// — the fresh `App::new` starts from cleared `world_events`/`lantern_sky`
    /// and its `from_wld` block restores the loaded temps; a failed swap
    /// (`WorldGen.cs:6711-6759`) leaves the current world untouched and stops
    /// before the atlas/rebuild milestones (runtime order log, c2417).
    #[test]
    fn c0220_failed_swap_leaves_world_events_and_lantern_sky_untouched() {
        // The load-failure path preserves both halves.
        let mut app = flow_app(None, vec![], vec![]);
        app.world_events.manual_lanterns = true;
        app.world_events.manual_party = true;
        let _ = super::order_witness::take();
        let err = app
            .swap_world(std::path::Path::new("nowhere-f212.trwld"))
            .expect_err("the missing world fails");
        assert!(!err.to_string().is_empty());
        assert_eq!(
            super::order_witness::take(),
            vec!["swap_load_world"],
            "the failed load stops before the atlas build and the App::new rebuild"
        );
        assert!(app.world_events.manual_lanterns, "manual lanterns survive");
        assert!(app.world_events.manual_party, "manual party survives");
    }

    /// c2280/c2282/c2283: `swap_world` carries the process-global cage
    /// animators, animation clocks/colour oscillators and UI statics across
    /// the `App::new` rebuild (saved before, restored after).
    #[test]
    fn c2280_swap_world_carries_process_state_across_the_rebuild() {
        let src = include_str!("mod.rs");
        let hook = format!("pub(crate) fn {}", "swap_world");
        let start = src.find(&hook).expect("swap_world");
        let body = &src[start..];
        let assign = body.find("*self = App::new(").expect("the rebuild");
        let (before, after) = body.split_at(assign);
        for (name, restore) in [
            ("carried_cages", "self.cages = carried_cages;"),
            ("carried_critter_cage", "self.critter_cage = carried_critter_cage;"),
            ("carried_anim_time", "self.anim_time = carried_anim_time;"),
            ("carried_disco", "self.disco = carried_disco;"),
            ("carried_disco_style", "self.disco_style = carried_disco_style;"),
            ("carried_master_color", "self.master_color = carried_master_color;"),
            ("carried_master_color_dir", "self.master_color_dir = carried_master_color_dir;"),
            ("carried_martian_light", "self.martian_light = carried_martian_light;"),
            ("carried_martian_light_dir", "self.martian_light_dir = carried_martian_light_dir;"),
            ("carried_map_style", "self.map_style = carried_map_style;"),
            ("carried_release_map_style", "self.release_map_style = carried_release_map_style;"),
            ("carried_hide_ui", "self.hide_ui = carried_hide_ui;"),
            ("carried_draw_diag", "self.draw_diag = carried_draw_diag;"),
            ("carried_show_frame_rate", "self.show_frame_rate = carried_show_frame_rate;"),
        ] {
            let save = format!("let {name} =");
            assert!(before.contains(save.as_str()), "swap_world takes {name} before App::new");
            assert!(after.contains(restore), "swap_world restores {name} after App::new");
        }
    }
}

/// Audit-09 MED/LOW wave fix6 — package M490 (`A09-0068`..`A09-0072`).
#[cfg(test)]
mod a09_m490_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A09-0068 — Host & Play (the port's `NetRole::Host`) is a C# client
    /// (`Main.netMode == 1`, `Main.cs:3121`): `ShouldPVPDraw` and
    /// `ShouldTeamSelectDraw` are true, so the PVP/team icons draw and click.
    #[test]
    fn a09_0068_host_and_play_draws_and_clicks_pvp_icons() {
        let mut app = flow_app(None, vec![], vec![]);
        app.pvp_icons_forced = false;
        assert!(matches!(app.net, NetRole::Off));
        assert!(!app.pvp_icon_state().pvp_draw, "SP draws no PVP icons");
        app.net = NetRole::Host(
            crate::net::Server::start(0, String::new()).expect("ephemeral listen host"),
        );
        assert!(!app.is_client(), "Host is not the Client role");
        let state = app.pvp_icon_state();
        assert!(
            state.pvp_draw,
            "Host & Play draws the PVP icon (`Main.cs:3121`, netMode == 1)"
        );
        assert!(
            state.team_select_draw,
            "ShouldTeamSelectDraw follows ShouldPVPDraw (`Main.cs:3123-3133`)"
        );
    }

    /// A09-0069 — `swap_world` carries the process-lifetime clocks/animation
    /// state the C# never resets on `LoadWorld`: the `GlobalTimeWrappedHourly`
    /// wall-clock anchor (`Main.cs:17120`), `timeForVisualEffects`
    /// (`Main.cs:17437-17439`), `_ambientWindSys` (`Main.cs:2491`) and
    /// `musicPitch` (`Main.cs:778`).
    #[test]
    fn a09_0069_swap_world_carries_process_clocks_wind_and_pitch() {
        let src = include_str!("mod.rs");
        let swap_at = src.find("pub(crate) fn swap_world(").expect("swap_world");
        let new_at = src.find("pub(crate) fn new(").expect("App::new");
        let body = &src[swap_at..new_at];
        let assign = body.find("*self = App::new(").expect("the rebuild");
        let (before, after) = body.split_at(assign);
        for (name, restore) in [
            (
                "carried_anim_clock_anchor",
                "self.anim_clock_anchor = carried_anim_clock_anchor;",
            ),
            (
                "carried_time_for_visuals",
                "self.time_for_visuals = carried_time_for_visuals;",
            ),
            (
                "carried_ambient_wind",
                "self.ambient_wind = carried_ambient_wind;",
            ),
            ("carried_music_pitch", "self.music_pitch = carried_music_pitch;"),
        ] {
            assert!(
                before.contains(&format!("let {name} =")),
                "swap_world takes {name} before App::new"
            );
            assert!(
                after.contains(restore),
                "swap_world restores {name} after App::new"
            );
        }
    }

    /// A09-0070 — `WorldFile.cs:781` `NPC.setFireFlyChance()` runs outside
    /// every `SwapRandom`; `WorldGen.genRand` is `Main.rand`
    /// (`WorldGen.cs:4349`, `NPC.cs:94641-94659`), so the load roll (swap
    /// replay + `App::new`) draws on the bare `Main.rand` stand-in
    /// (`rngs.global()`), not on `UpdateTime`. Only the nightly prelude keeps
    /// the `UpdateTime` stream (`Main.cs:67065`).
    #[test]
    fn a09_0070_load_firefly_rolls_draw_on_global_not_update_time() {
        let src = include_str!("mod.rs");
        let swap_at = src.find("pub(crate) fn swap_world(").expect("swap_world");
        let new_at = src.find("pub(crate) fn new(").expect("App::new");
        let swap_body = &src[swap_at..new_at];
        let replay_at = swap_body.find("set_firefly_chances(").expect("swap replay");
        let replay = &swap_body[replay_at..(replay_at + 160).min(swap_body.len())];
        assert!(
            replay.contains("self.rngs.global()"),
            "swap_world replays firefly on the carried bare Main.rand"
        );
        assert!(!replay.contains("UpdateTime"), "not the UpdateTime stream");
        // CRLF-safe: the source file uses `\r\n` line endings.
        let new_end = new_at
            + src[new_at..]
                .find("\n}\r\n")
                .or_else(|| src[new_at..].find("\n}\n"))
                .expect("impl end");
        let new_body = &src[new_at..new_end];
        let load_at = new_body
            .find("set_firefly_chances(")
            .expect("App::new load roll");
        let load = &new_body[load_at..(load_at + 160).min(new_body.len())];
        assert!(
            load.contains("rngs.global()"),
            "App::new load roll draws on the bare Main.rand"
        );
        assert!(!load.contains("UpdateTime"), "not the UpdateTime stream");
        let clock = include_str!("../world_sim/clock.rs");
        let night_at = clock
            .find("fn start_night_prelude(")
            .expect("start_night_prelude");
        let night = &clock[night_at..(night_at + 6000).min(clock.len())];
        assert!(
            night.contains("set_firefly_chances(&mut app.world, rng)"),
            "the nightly prelude keeps the UpdateTime stream"
        );
    }

    /// A09-0071 — the no-world front-end sentinel (`load_world("")`,
    /// `World::new("", 8401, 2401)`, default `num_clouds == 0`) is not a
    /// generated world: `App::new` keeps the ctor's 200 clouds
    /// (`Main.cs:1358`, `:11179`; docs/ANALYSIS.md:3394) instead of copying 0.
    #[test]
    fn a09_0071_front_end_sentinel_keeps_the_200_cloud_deck() {
        let (world, sections) = load_world(&front_end_world_path()).expect("sentinel loads");
        assert_eq!(world.num_clouds, 0, "sentinel World::new default");
        assert!(!sections.loaded, "the sentinel is not a loaded world");
        assert_eq!(
            crate::cloud::CloudField::new(world.seed).num_clouds,
            200,
            "the ctor default is 200"
        );
        let src = include_str!("mod.rs");
        let gate_at = src
            .find("if !is_front_end_world_path(&world_path) {")
            .expect("front-end sentinel gate");
        let gate = &src[gate_at..(gate_at + 140).min(src.len())];
        assert!(
            gate.contains("cloud_field.num_clouds = world.num_clouds.max(0);"),
            "the world.num_clouds copy is gated off the front-end sentinel"
        );
    }

    /// A09-0072 — `NamedRngs` exists before the cloud load rolls: `cloudBGActive`
    /// (`WorldFile.cs:2170`, `LoadWorldFlags` after the `.plr` load) and
    /// `weatherCounter` (`:777`, load tail) draw on `rngs.global()` through
    /// `load_from_world` / `arm_weather_counter`; the private
    /// `LOAD_WEATHER_SEED` stream is gone.
    #[test]
    fn a09_0072_app_new_cloud_load_rolls_use_the_shared_global_stream() {
        let src = include_str!("mod.rs");
        let new_at = src.find("pub(crate) fn new(").expect("App::new");
        // CRLF-safe: the source file uses `\r\n` line endings.
        let new_end = new_at
            + src[new_at..]
                .find("\n}\r\n")
                .or_else(|| src[new_at..].find("\n}\n"))
                .expect("impl end");
        let app_new = &src[new_at..new_end];
        let rngs_at = app_new
            .find("let mut rngs = NamedRngs::new(world.seed as i32);")
            .expect("NamedRngs built in App::new");
        let cloud_at = app_new
            .find("let mut cloud_field = crate::cloud::CloudField::new(world.seed);")
            .expect("CloudField built in App::new");
        assert_eq!(
            app_new
                .matches("let mut rngs = NamedRngs::new(world.seed as i32);")
                .count(),
            1,
            "one NamedRngs in App::new"
        );
        assert!(
            rngs_at < cloud_at,
            "NamedRngs is built before the cloud load rolls"
        );
        assert!(
            app_new.contains("cloud_field.load_from_world(&world, rngs.global());"),
            "cloudBGActive (`:2170`) draws on the bare global stream"
        );
        assert!(
            app_new.contains("cloud_field.arm_weather_counter(rngs.global());"),
            "weatherCounter (`:777`) draws on the bare global stream"
        );
        assert!(
            !app_new.contains("arm_weather_counter(world.seed)"),
            "no seed-only stand-in call remains"
        );
        let cloud_src = include_str!("../cloud.rs");
        assert!(
            !cloud_src.contains("LOAD_WEATHER_SEED"),
            "the private LOAD_WEATHER_SEED stream is removed"
        );
        let flow_src = include_str!("flow.rs");
        assert!(
            flow_src.contains("cloud_field.arm_weather_counter(rngs.global())"),
            "flow_app builds NamedRngs before arming the counter"
        );
    }
}

/// Audit 3 F616 tests (`c0200`, `13/a13-163`).
#[cfg(test)]
mod f616_audit3_tests {
    use super::*;

    /// c0200: `Player.cs:56070-56084` — `.plr` inventory air is only the
    /// `num7 >= ItemID.Count` / `netDefaults(0)` arm; otherwise
    /// `inventory[num6].netDefaults(num7)` maps the legacy negative ids (-1 ->
    /// 3521, `Item.cs:1206-1362`), `stack = fileIO.ReadInt32()` is stored raw
    /// (a negative clamps to 0 here — documented `u32 count` deviation,
    /// `docs/ANALYSIS.md`) and `Prefix(fileIO.ReadByte())` rejects a prefix on
    /// a non-prefixable kind (Wood 9 keeps 0, `Item.cs:505-512`).
    #[test]
    fn c0200_plr_inventory_slot_keeps_positive_type_with_nonpositive_stack() {
        let zero = super::plr_inventory_slot(9, 0, 12);
        assert_eq!(zero.kind, 9, "type > 0 survives stack == 0 (:56082-56083)");
        assert_eq!(zero.count, 0);
        assert_eq!(
            zero.prefix, 0,
            "Wood (9) cannot have prefixes: Item.Prefix(12) returns false (Item.cs:509-512), leaving 0"
        );
        let neg = super::plr_inventory_slot(9, -5, 0);
        assert_eq!(
            (neg.kind, neg.count),
            (9, 0),
            "negative stack clamps to 0 (u32 count; documented deviation)"
        );
        let air = super::plr_inventory_slot(0, 5, 0);
        assert_eq!(
            (air.kind, air.count, air.prefix),
            (0, 5, 0),
            "type 0 takes the else arm and keeps its raw stack (:56082-56083)"
        );
        assert_eq!(
            super::plr_inventory_slot(-1, 5, 0).kind,
            3521,
            "netDefaults(-1) -> 3521 (Item.cs:1212-1214)"
        );
        assert_eq!(
            super::plr_inventory_slot(6196, 1, 0),
            EMPTY_SLOT,
            "type >= ItemID.Count is air (:56070-56072)"
        );
        let ok = super::plr_inventory_slot(3507, 1, 65);
        assert_eq!(
            (ok.kind, ok.count, ok.prefix),
            (3507, 1, 65),
            "Copper Shortsword is prefixable; 65 passes TryGetPrefixStatMultipliers (:558)"
        );
    }

    /// fix7 c0198 — `apply_loaded_character` restores the four `.plr` temp slots
    /// (`SetPlayerDataToOutOfClassFields`, `Player.cs:55711-55736`), so an MP
    /// Join / CharPlay hydration does not leave cursor/sacrifice/guide/reforge
    /// empty for the next save to overwrite.
    #[test]
    fn a5_c0198_apply_loaded_character_restores_temp_slots() {
        let _env = super::tr_hooks::ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let Some(content) = find_content_dir() else {
            eprintln!("no assets/Content junction: skipping the c0198 temp-slot test");
            return;
        };
        assets::set_content_dir(content.clone());
        let dir = crate::test_world_helpers::test_scratch("a5-c0198-temp-slots");
        let path = dir.join("Temps.trwld");
        let mut w = World::new("Temps".into(), 64, 64);
        w.compute_column_surface();
        save::save(&path, &w, &save::WorldSide::default()).unwrap();
        let plr = dir.join("Temps.plr");
        crate::player_file::write_player_file(
            &plr,
            &crate::player_file::PlayerFileWrite {
                name: "Temps".into(),
                temp_slots: [
                    Some((3507, 1, 0)),
                    Some((1, 5, 0)),
                    Some((2, 7, 0)),
                    Some((4, 1, 0)),
                ],
                ..Default::default()
            },
        )
        .expect("the .plr writes");
        let (mut world, sections) = load_world(&path).unwrap();
        let (atlas, font_atlas, lookups, stats) = build_atlas_reusing_static(
            &mut world,
            &content.join("Images"),
            &mut None,
            &mut None,
        )
        .expect("boot atlas");
        let mut app = App::new(
            settings::Settings::default(),
            world,
            sections,
            path.clone(),
            atlas,
            font_atlas,
            lookups,
            stats,
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        app.mouse_favorited = true;
        app.reforge_favorite = true;
        app.apply_loaded_character(&crate::player_file::read_player_file(&plr).unwrap());
        assert_eq!(app.mouse_item, super::plr_inventory_slot(3507, 1, 0));
        assert_eq!(app.journey.sacrifice, super::plr_inventory_slot(1, 5, 0));
        assert_eq!(app.guide_item, super::plr_inventory_slot(2, 7, 0));
        assert_eq!(app.reforge_slot, super::plr_inventory_slot(4, 1, 0));
        assert!(!app.mouse_favorited, "C# assigns a fresh Item (favorited false)");
        assert!(!app.reforge_favorite, "C# assigns a fresh Item (favorited false)");
        crate::test_world_helpers::remove_scratch(&dir);
    }
}

/// A09-0053/A09-0055/A09-0056/A09-0057 — audit-09 MED/LOW wave fix6, M487.
#[cfg(test)]
mod a09_m487_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A09-0053 — `ItemSlot.RecordLoadoutChange` (`ItemSlot.cs:2800-2803`)
    /// stamps `Main.timeForVisualEffects` (ticks), not `anim_time * 60`.
    #[test]
    fn a09_0053_loadout_change_stamps_time_for_visuals() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        // Focus-pause / fps drift makes the seconds clock and the tick
        // counter disagree; the flash consumer compares against the ticks.
        app.anim_time = 12.0;
        app.time_for_visuals = 700.0;
        assert!(app.try_switching_loadout(1));
        assert_eq!(app.loadout_change_time, 700.0, "stamped with time_for_visuals");
        assert_eq!(
            ui::inventory::loadout_flash(
                app.loadout_change_time,
                app.time_for_visuals as f32,
                true
            ),
            0.125,
            "the flash starts at its peak on the switch tick"
        );
        // The wrapped visual clock (216000 % 216000) stamps 5, not > wrap.
        app.time_for_visuals = 216000.0 + 5.0;
        assert!(app.try_switching_loadout(0));
        assert_eq!(app.loadout_change_time, 5.0);
    }

    /// A09-0055 — `PlayerInput.WritingText` (`PlayerInput.cs:1516-1519`) clears
    /// the pressed keyboard list: map zoom/alpha, MapStyle and ViewZoom must
    /// ignore held keyboard keys while a search bar owns the keyboard.
    #[test]
    fn a09_0055_map_and_zoom_keys_ignore_keyboard_while_text_input_active() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("a09_55".into(), 260, 200);
        app.map = Some(map::WorldMap::new(&app.world));
        app.settings.map_enabled = true;
        app.map_style = 1;
        app.release_map_style = true;
        app.keys.insert(KeyCode::Tab);
        app.keys.insert(KeyCode::NumpadAdd);
        app.keys.insert(KeyCode::Equal); // "OemPlus"
        crate::ui::crafting::set_search_focused(true);
        assert!(app.text_input_active(), "a focused search bar is WritingText");
        let scale0 = app.map.as_ref().unwrap().minimap_scale;
        app.update_minimap_zoom_keys();
        app.update_map_style_keys();
        app.update_view_zoom_keys();
        let scale_search = app.map.as_ref().unwrap().minimap_scale;
        let style_search = app.map_style;
        let zoom_search = app.zoom;
        crate::ui::crafting::set_search_focused(false);
        assert_eq!(scale_search, scale0, "MapZoomIn silent while WritingText");
        assert_eq!(style_search, 1, "Tab MapStyle does not cycle while WritingText");
        assert_eq!(zoom_search, 1.0, "OemPlus ViewZoomIn ignored while WritingText");
        // WritingText ends: the same held keys act.
        app.update_minimap_zoom_keys();
        app.update_map_style_keys();
        app.update_view_zoom_keys();
        assert_eq!(
            app.map.as_ref().unwrap().minimap_scale,
            scale0 * ui::minimap::ZOOM_IN_MULTIPLIER
        );
        assert_eq!(app.map_style, 2, "Tab cycles 1 -> 2 once text input ends");
        assert!((app.zoom - 1.02).abs() < 1e-6, "OemPlus zooms in");
    }

    /// A09-0056 — `PlayerInput.cs:1506-1510`: with `Main.gameMenu &&
    /// !WritingText` the active profile is `KeyboardUI`, which has no
    /// `ViewZoomIn`/`ViewZoomOut` rows (`:2128-2145`); the world keeps
    /// `Keyboard`.
    #[test]
    fn a09_0056_view_zoom_uses_keyboard_ui_profile_in_the_game_menu() {
        let mut app = flow_app(None, vec![], vec![]);
        app.menu = Some(crate::menu::Menu::new(
            crate::settings::Settings::default(),
            String::new(),
        ));
        app.keys.insert(KeyCode::Equal); // "OemPlus"
        app.update_view_zoom_keys();
        assert_eq!(app.zoom, 1.0, "KeyboardUI carries no ViewZoomIn row");
        // A writing-text legacy page keeps the Keyboard profile, but
        // WritingText clears the pressed keys (`PlayerInput.cs:1516-1519`).
        app.menu.as_mut().unwrap().page = crate::menu::Page::JoinIp;
        app.update_view_zoom_keys();
        assert_eq!(app.zoom, 1.0, "WritingText clears the pressed keyboard list");
        // The connecting overlay is not WritingText (`Main.cs:49948-49985`):
        // still KeyboardUI (no zoom row), so the zoom stays put.
        app.menu.as_mut().unwrap().connecting = true;
        app.update_view_zoom_keys();
        assert_eq!(app.zoom, 1.0, "connecting overlay is KeyboardUI");
        // Leaving the menu returns to the gameplay Keyboard profile.
        app.menu = None;
        app.update_view_zoom_keys();
        assert!((app.zoom - 1.02).abs() < 1e-6, "in-world OemPlus zooms in");
    }

    /// A09-0057 — the update pass (`Main.cs:18656-18660`) calls
    /// `SetZoom_MouseInWorld` (`PlayerInput.cs:2570`) before this tick's zoom
    /// keys reach the draw: it divides by the LAST draw's RenderZoom, not the
    /// just-stepped `self.zoom`.
    #[test]
    fn a09_0057_mouse_world_and_icon_cache_read_the_last_draws_zoom() {
        let mut app = flow_app(None, vec![], vec![]);
        let screen = Vec2::new(1280.0, 720.0); // ForcedMinimumZoom 1.0
        app.camera = Vec2::ZERO;
        app.zoom = 1.5; // the zoom key just stepped GameZoomTarget for the draw
        app.last_draw_zoom = 1.0; // the previous draw's GameViewMatrix zoom
        app.mouse_pos = Vec2::new(640.0 + 100.0, 360.0);
        assert_eq!(
            app.mouse_world(screen),
            Vec2::new(100.0, 0.0),
            "update pass divides by the previous draw's RenderZoom 1.0"
        );
        app.item_icon_cache_update(1234);
        assert_eq!(app.item_icon_cache_pos, Vec2::new(740.0, 360.0));
        // The draw writes the new zoom; the next update reads 1.5.
        app.last_draw_zoom = 1.5;
        assert_eq!(
            app.mouse_world(screen),
            Vec2::new(66.0, 0.0),
            "100 / 1.5 = 66.67 -> (int) 66"
        );
        app.item_icon_cache_update(1234);
        assert_eq!(app.item_icon_cache_pos, Vec2::new(706.0, 360.0));
    }
}

/// A09-0063/A09-0064/A09-0065/A09-0066 — audit-09 MED/LOW wave fix6, M489.
#[cfg(test)]
mod a09_m489_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A09-0063 — `Main.cs:42667` force-closes `InReforgeMenu` on
    /// `talkNPC == -1` (`dropItemCheck` returns the slot item).
    #[test]
    fn a09_0063_reforge_force_closes_when_the_talk_latch_clears() {
        let mut app = flow_app(None, vec![], vec![]);
        app.coins = 100_000;
        app.inventory_open = true;
        app.in_reforge_menu = true;
        app.talk_npc = Some(0);
        app.reforge_slot = ItemSlot {
            kind: 1,
            name: "Iron Pickaxe",
            count: 1,
            prefix: 0,
        };
        // Live talk + no shop/chest: the menu stays open and the slot keeps
        // its item.
        app.update_reforge_menu();
        assert!(app.in_reforge_menu, "talkNPC >= 0 keeps the reforge menu open");
        assert_eq!(app.reforge_slot.count, 1);
        // `SetTalkNPC(-1)`: the next frame force-closes and returns the item.
        app.talk_npc = None;
        app.update_reforge_menu();
        assert!(
            !app.in_reforge_menu,
            "talkNPC == -1 force-closes (Main.cs:42667)"
        );
        assert_eq!(app.reforge_slot.count, 0, "the slot item returned");
        assert!(
            app.inventory.iter().any(|sl| sl.kind == 1 && sl.count == 1),
            "the pickaxe returned to the inventory via dropItemCheck"
        );
    }

    /// A09-0064 — `Player.HealEffect` (`Player.cs:4514-4517`) sends one
    /// `35 PlayerHeal` (`PlayerSend::Heal`) on a net client; SP sends none.
    #[test]
    fn a09_0064_nurse_heal_queues_player_heal_on_a_client_only() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let heal = |net: NetRole| -> (i32, Vec<crate::app::net_player_sync::PlayerSend>) {
            let mut app = flow_app(None, vec![], vec![]);
            let mut player = crate::player::Player::spawn(&app.world);
            player.hp = player.max_hp / 2;
            let missing = player.stat_life_max2 - player.hp;
            app.player = Some(player);
            app.coins = 100_000;
            app.net = net;
            app.net_player_outbox.clear();
            assert!(app.nurse_heal(), "the paid heal succeeds");
            (missing, app.net_player_outbox)
        };
        let server = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        let (missing, out) = heal(NetRole::Client(
            crate::net::Client::connect(server.addr()).expect("loopback connect"),
        ));
        assert_eq!(
            out,
            vec![crate::app::net_player_sync::PlayerSend::Heal {
                amount: missing.clamp(0, i16::MAX as i32) as i16
            }],
            "a net client queues one 35 PlayerHeal with the missing amount"
        );
        let (_, sp_out) = heal(NetRole::Off);
        assert!(sp_out.is_empty(), "single-player sends no 35 PlayerHeal");
    }

    /// A09-0065 — `CanPauseGame`'s autoPause arm `InGameUI.IsVisible`
    /// (`Main.cs:17601`) catches the emote wheel and the debug
    /// command/loadout overlays (`IngameFancyUI.OpenUIState`).
    #[test]
    fn a09_0065_autopause_pauses_on_the_emote_wheel_and_debug_overlays() {
        let mut app = flow_app(None, vec![], vec![]);
        app.settings.auto_pause = true;
        app.emotes.menu_open = true;
        assert!(app.can_pause_game(), "autoPause + emote wheel pauses");
        app.settings.auto_pause = false;
        assert!(
            !app.can_pause_game(),
            "without autoPause the emote wheel is not a named pause state"
        );
        app.emotes.menu_open = false;
        app.settings.auto_pause = true;
        app.debug_commands_open = true;
        assert!(
            app.can_pause_game(),
            "autoPause + debug commands overlay pauses"
        );
        app.debug_commands_open = false;
        app.debug_loadouts_open = true;
        assert!(
            app.can_pause_game(),
            "autoPause + debug loadouts overlay pauses"
        );
        app.settings.auto_pause = false;
        assert!(
            !app.can_pause_game(),
            "without autoPause neither debug overlay pauses"
        );
        app.debug_loadouts_open = false;
        assert!(!app.can_pause_game());
    }

    /// A09-0066 — `Main.cs:17600` `LocalPlayer.sign >= 0` in the autoPause
    /// arm is the live open-sign latch (`Player::sign`), not only the keyboard
    /// editor.
    #[test]
    fn a09_0066_autopause_pauses_on_an_open_sign() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.settings.auto_pause = true;
        assert!(!app.can_pause_game(), "no open sign never pauses");
        app.player.as_mut().unwrap().sign = 3;
        assert!(
            app.can_pause_game(),
            "autoPause + open sign (sign >= 0) pauses"
        );
        app.settings.auto_pause = false;
        assert!(!app.can_pause_game(), "the sign is only in the autoPause arm");
    }
}

/// A09-0058/A09-0059/A09-0060/A09-0061/A09-0062 — audit-09 MED wave fix6, M488.
#[cfg(test)]
mod a09_m488_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A09-0058 — `Main.DrawBG` (`Main.cs:65726-65740`): the in-world virtual
    /// keyboard (`Main.InGameUI`) is not `Main.gameMenu`; it must keep the
    /// world background and the normal bgDelay instead of the menu override.
    #[test]
    fn a09_0058_in_world_keyboard_is_not_game_menu_in_bg_visibility() {
        let req = || ui::keyboard::Request {
            label: String::new(),
            initial: String::new(),
            allow_empty: true,
            max_length: 100,
            context: ui::keyboard::Context::Text,
        };
        let mut app = flow_app(None, vec![], vec![]);
        app.world.day_time = false;
        app.scene_metrics.zone_beach = false;
        app.scene_metrics.zone_glowshroom = false;
        app.scene_metrics.zone_desert = false;
        app.scene_metrics.zone_hallow = false;
        app.scene_metrics.zone_corrupt = false;
        app.scene_metrics.zone_crimson = false;
        app.scene_metrics.zone_jungle = false;
        app.scene_metrics.zone_snow = false;
        app.bg_style = 3;
        app.bg_delay = 5;
        app.bg_instant = 0;
        app.open_keyboard_with_tail(req(), None, KeyboardTail::SignEdit);
        app.update_bg_visibility();
        assert_eq!(app.bg_style, 3, "in-world keyboard keeps the world bg style");
        assert_eq!(app.bg_delay, 6, "the ordinary delay step ran, not the 1000 pin");
        // A front-end keyboard (not in-world) is still gameMenu.
        let mut menu_app = flow_app(None, vec![], vec![]);
        menu_app.world.day_time = false;
        menu_app.bg_style = 3;
        menu_app.bg_instant = 0;
        menu_app.open_keyboard(req(), FrontScreen::CharSelect);
        menu_app.update_bg_visibility();
        assert_eq!(menu_app.bg_style, 1, "night gameMenu forces bgStyle 1");
    }

    /// A09-0059 — shop and reforge menu close when `talkNPC == -1`
    /// (`Main.cs:42878`, `Main.cs:42667`), and the savings latch resets
    /// (`ItemSlot.cs:516-521`).
    #[test]
    fn a09_0059_talk_end_closes_shop_and_savings_latch() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        app.shop_npc = Some(0);
        app.talk_npc = Some(0);
        app.custom_currency_for_savings = 3817;
        app.update_shop_close();
        assert_eq!(app.shop_npc, Some(0), "a live talk keeps the shop open");
        app.talk_npc = None;
        app.update_shop_close();
        assert_eq!(app.shop_npc, None, "talkNPC == -1 closes the shop");
        assert_eq!(
            app.custom_currency_for_savings,
            crate::custom_currency::CURRENCY_NONE,
            "the savings latch resets with the talk"
        );
        app.custom_currency_for_savings = 3817;
        app.update_shop_savings_latch();
        assert_eq!(
            app.custom_currency_for_savings,
            crate::custom_currency::CURRENCY_NONE
        );
        // Reforge menu: live talk keeps it, the talk end force-closes and returns.
        let mut r = flow_app(None, vec![], vec![]);
        r.inventory_open = true;
        r.in_reforge_menu = true;
        r.talk_npc = Some(0);
        r.reforge_slot = ItemSlot {
            kind: 1,
            name: registry::name(1),
            count: 1,
            prefix: 0,
        };
        r.update_reforge_menu();
        assert!(r.in_reforge_menu, "live talk keeps the reforge menu open");
        r.talk_npc = None;
        r.update_reforge_menu();
        assert!(!r.in_reforge_menu, "talkNPC == -1 closes the reforge menu");
        assert_eq!(r.reforge_slot.count, 0, "the slot item returned");
        assert!(
            r.inventory.iter().any(|sl| sl.kind == 1 && sl.count == 1),
            "the item went back to the inventory"
        );
    }

    /// A09-0060 — `Player.SetTalkNPC` (`Player.cs:4379`): the max-happiness
    /// achievement gate reads `npc.homeless`, not `home.is_some()`.
    #[test]
    fn a09_0060_talk_happiness_gate_uses_homeless_flag_not_home_coords() {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let completed = |app: &App| {
            app.achievements
                .list
                .iter()
                .any(|a| a.name == "TALK_TO_NPC_AT_MAX_HAPPINESS" && a.completed)
        };
        // A homeless NPC with stale home coords never awards it.
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        let mut nurse = Npc::new(NpcKind::Nurse, 32.0, 100.0, 1, 0.0);
        nurse.hp = nurse.max_hp;
        nurse.home = Some((2, 6));
        nurse.homeless = true;
        app.npcs.push(nurse);
        app.set_talk_npc(Some(0));
        assert_eq!(app.shopping_settings.price_adjustment, 1.5);
        assert!(!completed(&app), "homeless NPC refuses the achievement");
        // Not homeless with home=None: housed per npc.homeless, and the loved
        // Arms Dealer + Princess beside the (-1,-1) anchor land at 0.79.
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        let mut nurse = Npc::new(NpcKind::Nurse, 0.0, 0.0, 1, 0.0);
        nurse.hp = nurse.max_hp;
        nurse.home = None;
        nurse.homeless = false;
        app.npcs.push(nurse);
        let mut arms = Npc::new(NpcKind::ArmsDealer, 0.0, 0.0, 1, 0.0);
        arms.hp = arms.max_hp;
        arms.home = Some((0, 0));
        app.npcs.push(arms);
        let mut princess = Npc::new(NpcKind::Princess, 0.0, 0.0, 1, 0.0);
        princess.hp = princess.max_hp;
        princess.home = Some((0, 0));
        app.npcs.push(princess);
        app.set_talk_npc(Some(0));
        assert!(
            app.shopping_settings.price_adjustment <= 0.82,
            "mood {} should be <= 0.82",
            app.shopping_settings.price_adjustment
        );
        assert!(
            completed(&app),
            "homeless=false with home=None must award the achievement"
        );
    }

    /// A09-0061 — `Player.GetItem` (`Player.cs:39764-39783`, `:39951`):
    /// favorited incoming items scan empty slots forward and keep the bit.
    #[test]
    fn a09_0061_return_reforge_keeps_favorite_and_scans_forward() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory[0] = ItemSlot {
            kind: 3,
            name: registry::name(3),
            count: 1,
            prefix: 0,
        };
        app.reforge_slot = ItemSlot {
            kind: 38,
            name: registry::name(38),
            count: 1,
            prefix: 0,
        };
        app.reforge_favorite = true;
        app.return_reforge_slot();
        assert_eq!(
            (app.inventory[1].kind, app.inventory[1].count),
            (38, 1),
            "favorited return fills the first empty slot forward"
        );
        assert!(
            app.favorite_slots.contains(&1),
            "the favorited bit follows the returned item"
        );
        // Unfavorited: reverse empty scan (last grid slot), no favorite bit.
        let mut app = flow_app(None, vec![], vec![]);
        app.reforge_slot = ItemSlot {
            kind: 38,
            name: registry::name(38),
            count: 1,
            prefix: 0,
        };
        app.reforge_favorite = false;
        app.return_reforge_slot();
        assert_eq!(app.inventory[INV - 1].kind, 38, "unfavorited scans reverse");
        assert!(!app.favorite_slots.contains(&(INV - 1)));
        // Closed inventory returns the favorited cursor stack the same way.
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.inventory_open = false;
        app.mouse_item = ItemSlot {
            kind: 38,
            name: registry::name(38),
            count: 1,
            prefix: 0,
        };
        app.mouse_favorited = true;
        crate::world_sim::items::drop_item_check(&mut app, false);
        assert_eq!(app.inventory[0].kind, 38);
        assert!(app.favorite_slots.contains(&0));
        assert!(!app.mouse_favorited);
    }

    /// A09-0062 — `return_reforge_slot`'s overflow keeps the
    /// `ReserveForLocalPlayer` enemy grab delay at the full 400-slot pool
    /// (`Item.cs:41949-41952`).
    #[test]
    fn a09_0062_return_reforge_overflow_applies_enemy_grab_delay_at_400() {
        let mut app = flow_app(None, vec![], vec![]);
        let filler = ItemSlot {
            kind: 3,
            name: registry::name(3),
            count: 1,
            prefix: 0,
        };
        for s in app.inventory.iter_mut() {
            *s = filler;
        }
        for s in app.equip.coins.iter_mut() {
            *s = filler;
        }
        for s in app.equip.ammo.iter_mut() {
            *s = filler;
        }
        app.items = (0..400)
            .map(|i| ItemDrop::new(3, 1, 0, 100.0 + i as f32, 100.0, 0.0, 0.0, 0.0))
            .collect();
        app.reforge_slot = ItemSlot {
            kind: 38,
            name: registry::name(38),
            count: 1,
            prefix: 0,
        };
        app.return_reforge_slot();
        assert_eq!(app.reforge_slot.count, 0, "the slot item left");
        assert_eq!(app.items.len(), 401, "the pool overflowed to slot 400");
        assert_eq!(app.items[400].kind, 38);
        assert_eq!(
            app.items[400].enemy_grab_delay_time,
            crate::item::DEFAULT_GRAB_DELAY,
            "ReserveForLocalPlayer applies the grab delay to the returned slot"
        );
    }
}

/// A09-0078/A09-0079/A09-0080/A09-0234/A09-0235 — audit-09 MED/LOW wave
/// fix6, M492.
#[cfg(test)]
mod a09_m492_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A09-0078 — `WorldFile.cs:781`'s `NPC.setFireFlyChance()` draws on the
    /// bare `Main.rand` (`rngs.global()`) and BEFORE `OnWorldLoad` builds the
    /// `AmbienceServer` (`AmbienceServer.cs:133`), so the global stream sees
    /// the firefly roll first and then the `Next(600, 7200)`; the load must
    /// not touch the `UpdateTime` stream (that one is only for the nightly
    /// `start_night_prelude`).
    #[test]
    fn a09_0078_load_firefly_roll_precedes_ambience_on_global() {
        let _env = crate::app::tr_hooks::ENV_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut world = World::new("firefly".into(), 200, 300);
        world.world_surface = 200.0;
        world.rock_layer = 240.0;
        world.seed = 42;
        world.compute_column_surface();
        let mut app = App::new(
            settings::Settings::default(),
            world,
            WorldSections::native(save::WorldSide::default()),
            crate::test_world_helpers::test_scratch("m492-firefly").join("w.trwld"),
            tr_render::Atlas::build(Vec::new(), 8192),
            None,
            assets::Lookups::default(),
            (0, 0, 0, 0),
            None,
            audio::Audio::default(),
            audio::MusicSystem::default(),
        );
        let mut probe_world = World::new("probe".into(), 8, 8);
        let mut probe_rngs = NamedRngs::new(42);
        // `WorldFile.cs:777` `Main.weatherCounter = WorldGen.genRand.Next(3600, 18000)`
        // (A09-0072) draws on the bare `Main.rand` just before `:781`.
        let _weather_counter = probe_rngs.global().next_range(3600, 18000);
        crate::world_sim::clock::set_firefly_chances(&mut probe_world, probe_rngs.global());
        let _amb = crate::ambience::Ambience::new_at_world_load(probe_rngs.global(), false);
        assert_eq!(
            app.world.firefly_chance, probe_world.firefly_chance,
            "fireflyChance from the global roll"
        );
        assert_eq!(app.world.butterfly_chance, probe_world.butterfly_chance);
        assert_eq!(app.world.stink_bug_chance, probe_world.stink_bug_chance);
        assert_eq!(app.world.firefly_multiple, probe_world.firefly_multiple);
        assert_eq!(
            *app.rngs.global(),
            *probe_rngs.global(),
            "firefly roll then the ambience Next(600, 7200), both on global"
        );
        assert!(
            !app.rngs.is_created(crate::app::RngKey::UpdateTime),
            "the load-tail roll must not advance the UpdateTime stream"
        );
    }

    /// A09-0079 — `WorldGen.cs:6779-6782` runs the `anglerWhoFinishedToday`
    /// derive only for `Main.netMode == 0`; the port gates it on the resolved
    /// `NetRole::Off` (`App::new`) and a host clears the single-player flags
    /// (`start_hosting`, the in-process dedicated-server stand-in).
    #[test]
    fn a09_0079_angler_derive_is_single_player_only() {
        let mut sp = World::new("sp".into(), 8, 8);
        sp.angler_who_finished_today = vec!["Steve".into()];
        derive_angler_on_load(true, &mut sp, "Steve");
        assert!(sp.angler_quest_finished, "single player derives the flag");
        assert!(sp.angler_quest_turned_in);
        let mut mp = World::new("mp".into(), 8, 8);
        mp.angler_who_finished_today = vec!["Steve".into()];
        derive_angler_on_load(false, &mut mp, "Steve");
        assert!(!mp.angler_quest_finished, "client/host skips the derive");
        assert!(!mp.angler_quest_turned_in);
        let src = include_str!("mod.rs");
        let role_at = src
            .find("let mut net_role = NetRole::Off;")
            .expect("App::new resolves net_role");
        let single_at = src
            .find("let single_player_world_entry =")
            .expect("App::new computes the single-player world-entry gate");
        let gate = &src[single_at..single_at + 160];
        assert!(
            gate.contains("!hosting_swap") && gate.contains("join_target.is_none()"),
            "the gate excludes Host & Play (`!hosting_swap`) and a pending auto-join"
        );
        let derive_at = src
            .find("derive_angler_on_load(single_player_world_entry, &mut world, &player_name);")
            .expect("App::new calls the gated derive");
        assert!(
            derive_at > single_at && single_at > role_at,
            "the derive call must sit after the join connect, gated on single_player_world_entry"
        );
        let clicks = include_str!("clicks.rs");
        let host_at = clicks.find("fn start_hosting(").expect("start_hosting");
        let reset_at = clicks[host_at..]
            .find("self.world.angler_quest_finished = false;")
            .expect("host clears the single-player flag");
        assert!(reset_at < 8000, "the host reset lives in start_hosting");
    }

    /// A09-0080 — the lazy atlas repack installs a brand-new `SpriteRenderer`
    /// (empty world range), so `ensure_world_sheets` must also invalidate the
    /// cached `WorldFrameKey`; otherwise a key-equal frame takes
    /// `begin_frame_keep_world()` against the empty renderer and draws no
    /// world pass.
    #[test]
    fn a09_0080_lazy_repack_invalidates_world_frame_cache() {
        let src = include_str!("mod.rs");
        let fn_at = src
            .find("pub(crate) fn ensure_world_sheets(&mut self)")
            .expect("ensure_world_sheets");
        let body = &src[fn_at..];
        let set_at = body
            .find("self.renderer = Some(renderer);")
            .expect("renderer install");
        let invalidate_at = body[set_at..]
            .find("self.world_key = None;")
            .expect("world_key must be invalidated after the renderer swap");
        assert!(
            invalidate_at < 500,
            "the world_key reset belongs right after the new renderer is installed"
        );
    }

    /// A09-0234 — `ItemIconCacheUpdate` (`Main.cs:47756`) stores `MouseScreen`
    /// built from the int `Main.mouseX/Y`, and `SetZoom_MouseInWorld`
    /// (`PlayerInput.cs:2570-2573`) transforms that int; the fractional winit
    /// pointer must truncate before the zoom divide, not after.
    #[test]
    fn a09_0234_item_icon_cache_truncates_pointer_before_zoom() {
        let mut app = flow_app(None, vec![], vec![]);
        let (sw, sh) = app.screen_size();
        let screen = Vec2::new(sw, sh);
        let half = screen * 0.5;
        app.last_draw_zoom = 1.5;
        let zoom = app.update_render_zoom(screen);
        assert!(zoom > 1.0, "the 1.5 zoom is active for this screen");
        app.mouse_pos = half + Vec2::new(10.7, 5.4);
        app.item_icon_cache_update(9);
        let want = Vec2::new(
            ((half.x + 10.0 / zoom) as i32) as f32,
            ((half.y + 5.0 / zoom) as i32) as f32,
        );
        assert_eq!(
            app.item_icon_cache_pos, want,
            "the zoom transform consumes the truncated int pointer"
        );
        let fractional = Vec2::new(
            ((half.x + 10.7 / zoom) as i32) as f32,
            ((half.y + 5.4 / zoom) as i32) as f32,
        );
        assert_ne!(want, fractional, "this probe separates int-first from float-first");
    }

    /// A09-0235 — `Spawn_LoadOutChange` (`ParticleOrchestrator.cs:2381-2382`)
    /// resolves `Main.player[IndexOfPlayerWhoInvokedThis]`; the local spawn's
    /// `players` slice is `[self.player]` (index 0 = the local player), so a
    /// client whose net slot `local_id` is non-zero must still emit its 40
    /// type-16 + 5 type-43 dusts.
    #[test]
    fn a09_0235_loadout_change_dust_spawns_with_nonzero_local_id() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        app.local_id = 7;
        let before = app.dust.slots().iter().filter(|d| d.active).count();
        let rng_before = app.rngs.global().clone();
        assert!(app.try_switching_loadout(1));
        let after = app.dust.slots().iter().filter(|d| d.active).count();
        assert_eq!(
            after - before,
            45,
            "40 type-16 + 5 type-43 LoadoutChange dusts for slot id 7"
        );
        assert_ne!(
            *app.rngs.global(),
            rng_before,
            "the loadout dust roll advanced the global stream"
        );
    }
}

/// A09-0236/A09-0237/A09-0238/A09-0239/A09-0240 — audit-09 MED/LOW wave
/// fix6, M493.
#[cfg(test)]
mod a09_m493_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A09-0236 — `DrawInterface_38_MouseCarriedObject` drops the carried
    /// head while `MouseDisplayItem` (`Main.cs:3167-3177`: `FakeCursorItem.Item`
    /// else `mouseItem`) is not air (`Main.cs:46349-46352`).
    #[test]
    fn a09_0236_fake_cursor_item_clears_the_mouse_npc_head() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory_open = true;
        let mut guide = crate::npc::Npc::new(crate::npc::NpcKind::Guide, 80.0, 80.0, 1, 0.0);
        guide.hp = guide.max_hp;
        let guide_type = guide.kind.net_id();
        app.npcs.push(guide);
        app.mouse_npc_index = 0;
        app.mouse_npc_type = guide_type;
        app.refresh_mouse_npc();
        assert_eq!((app.mouse_npc_index, app.mouse_npc_type), (0, guide_type));
        // The banner-claim fake cursor makes MouseDisplayItem non-air even
        // with an empty Main.mouseItem.
        app.fake_cursor.add(42, 1, 0);
        app.refresh_mouse_npc();
        assert_eq!(
            (app.mouse_npc_index, app.mouse_npc_type),
            (-1, -1),
            "MouseDisplayItem fake cursor clears the NPC head"
        );
    }

    /// A09-0237 + A09-0238 — the fullscreen-map drag anchor and delta read
    /// the integer `Main.mouseX/Y` (`PlayerInput.cs:1426-1427`,
    /// `Main.cs:56853-56864`), so the fractional winit pointer truncates.
    #[test]
    fn a09_0237_map_drag_truncates_the_cursor() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("dragint".into(), 260, 200);
        app.map = Some(map::WorldMap::new(&app.world));
        app.map.as_mut().unwrap().open = true;
        app.map.as_mut().unwrap().pos = [50.0, 50.0];
        app.mine_down = true;
        app.map_grab = Some([100.0, 100.0]);
        let scale0 = app.map.as_ref().unwrap().scale;
        app.mouse_pos = Vec2::new(140.9, 120.9);
        app.update_map_input();
        assert_eq!(
            app.map_grab,
            Some([140.0, 120.0]),
            "the anchor stores truncated mouseX/mouseY"
        );
        let d0 = map::map_drag_delta([40.0, 20.0], scale0);
        let pos = app.map.as_ref().unwrap().pos;
        assert_eq!(pos, [50.0 + d0[0], 50.0 + d0[1]], "integer delta pans");
        // Sub-pixel drift with the same integer cursor is no drag at all.
        app.mouse_pos = Vec2::new(140.99, 120.01);
        app.update_map_input();
        assert_eq!(
            app.map.as_ref().unwrap().pos,
            pos,
            "fractional sub-pixel drift does not pan"
        );
        assert_eq!(app.map_grab, Some([140.0, 120.0]));
        // The next whole-pixel move uses only the integer delta.
        let scale = app.map.as_ref().unwrap().scale;
        app.mouse_pos = Vec2::new(150.2, 121.9);
        app.update_map_input();
        let d1 = map::map_drag_delta([10.0, 1.0], scale);
        assert_eq!(
            app.map.as_ref().unwrap().pos,
            [pos[0] + d1[0], pos[1] + d1[1]]
        );
        assert_eq!(app.map_grab, Some([150.0, 121.0]));
    }

    /// A09-0239 — `UpdateViewZoomKeys` is gated on `!inFancyUI`
    /// (`Main.cs:17078`); the debug commands/loadouts lists
    /// (`ToolkitDebugCommands.cs:45`/`:887`) and the in-world worldgen debug
    /// overlay (`UIWorldGenDebug.cs:855`) open via `IngameFancyUI.OpenUIState`.
    #[test]
    fn a09_0239_view_zoom_keys_blocked_by_debug_overlays() {
        let mut app = flow_app(None, vec![], vec![]);
        app.zoom = 1.0;
        app.keys.insert(KeyCode::Equal); // "OemPlus" ViewZoomIn
        app.debug_commands_open = true;
        app.update_view_zoom_keys();
        assert_eq!(app.zoom, 1.0, "debug commands overlay blocks the zoom keys");
        app.debug_commands_open = false;
        app.debug_loadouts_open = true;
        app.update_view_zoom_keys();
        assert_eq!(app.zoom, 1.0, "debug loadouts overlay blocks the zoom keys");
        app.debug_loadouts_open = false;
        app.worldgen_debug_open = true;
        app.update_view_zoom_keys();
        assert_eq!(app.zoom, 1.0, "worldgen debug overlay blocks the zoom keys");
        app.worldgen_debug_open = false;
        app.update_view_zoom_keys();
        assert!((app.zoom - 1.02).abs() < 1e-6, "no overlay: OemPlus zooms in");
    }

    /// A09-0240 — `Main.MouseWorld` (`Main.cs:2946-2956`) mirrors Y under
    /// reversed gravity: `result.Y = screenPosition.Y + screenHeight - mouseY`.
    #[test]
    fn a09_0240_mouse_world_mirrors_y_under_reversed_gravity() {
        let mut app = flow_app(None, vec![], vec![]);
        app.player = Some(Player::spawn(&app.world));
        assert_eq!(app.player.as_ref().unwrap().grav_dir, 1.0);
        app.camera = Vec2::new(100.0, 200.0);
        app.zoom = 1.0;
        app.last_draw_zoom = 1.0;
        let screen = Vec2::new(1280.0, 720.0);
        app.mouse_pos = Vec2::new(640.0 + 10.7, 360.0 + 5.4);
        assert_eq!(app.mouse_world(screen), Vec2::new(110.0, 205.0));
        app.player.as_mut().unwrap().grav_dir = -1.0;
        // screenPosition.Y = 200 - 360 = -160; mouseY = 365;
        // result.Y = -160 + 720 - 365 = 195; X is unchanged.
        assert_eq!(
            app.mouse_world(screen),
            Vec2::new(110.0, 195.0),
            "gravDir == -1 mirrors Y around screenPosition + screenHeight"
        );
    }
}

/// A09-0243/A09-0245 — audit-09 MED/LOW wave fix6, M494.
#[cfg(test)]
mod a09_m494_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A09-0243 — `GetOrDropItem(reforgeItem, ReturnItemFromSlot)` plays the
    /// Grab/Coin chime per accepted fill site (`Player.cs:39879-39881`;
    /// `ReturnItemFromSlot` is NOT NoSound, `GetItemSettings.cs:17`) on the
    /// bare-`Main.rand` global stream, and keeps the favorite bit (`:39951`).
    #[test]
    fn a09_0243_return_reforge_slot_plays_the_pickup_chime_on_the_global_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        app.inventory = [crate::item::EMPTY_SLOT; crate::item::INV];
        app.equip.coins = [crate::item::EMPTY_SLOT; crate::inv::COINS];
        app.equip.ammo = [crate::item::EMPTY_SLOT; crate::inv::AMMO];
        app.favorite_slots.clear();
        app.reforge_slot = ItemSlot {
            kind: 3,
            name: crate::registry::name(3),
            count: 1,
            prefix: 0,
        };
        app.reforge_favorite = true;
        let mut witness = app.rngs.global().clone();
        let _ = witness.next_range(-10, 11); // case-7 Grab pitch (`LegacySoundPlayer.cs:725`)
        let before = app.audio.played_count();
        app.return_reforge_slot();
        assert_eq!(
            app.audio.played_count() - before,
            1,
            "one accepted fill site, one Grab chime"
        );
        assert_eq!(
            app.rngs.global().peek(),
            witness.peek(),
            "the pitch draw rides the bare-Main.rand global stream"
        );
        assert!(
            app.inventory[0].kind == 3 && app.inventory[0].count == 1,
            "the item returned to the empty slot"
        );
        assert!(
            app.favorite_slots.contains(&0),
            "inventory[i] = returnItem keeps the favorite bit"
        );
        assert_eq!(app.reforge_slot.count, 0, "the slot is cleared");
    }

    /// A09-0245 — `Player.Spawn` (`Player.cs:37909-37924`) zeroes cameraX/Y,
    /// raises mapTime to >= 5, sets instantBGTransitionCounter = 10 and arms
    /// maxQ. `enter_loaded_world` is the port's Spawn tail.
    #[test]
    fn a09_0245_enter_loaded_world_runs_the_player_spawn_camera_map_and_maxq_writes() {
        let mut app = flow_app(None, vec![], vec![]);
        app.map = Some(map::WorldMap::new(&app.world));
        assert_eq!(app.map.as_ref().unwrap().map_time(), 0, "fresh map starts at 0");
        app.bg_instant = 0;
        app.camera_state.camera_x = 5.0;
        app.camera_state.camera_y = -8.0;
        app.gfx_quality.max_q = false;
        app.enter_loaded_world();
        assert_eq!(app.bg_instant, 10, "instantBGTransitionCounter = 10");
        assert_eq!(app.camera_state.camera_x, 0.0, "Main.cameraX = 0f");
        assert_eq!(app.camera_state.camera_y, 0.0, "Main.cameraY = 0f");
        assert_eq!(
            app.map.as_ref().unwrap().map_time(),
            5,
            "if (mapTime < 5) mapTime = 5"
        );
        assert!(app.gfx_quality.max_q_armed(), "Main.maxQ = true");
    }

    /// A09-0242 — `Main.cs:63642-63644` pins `bgDelay = 1000` only for
    /// `gameMenu || netMode == 2`; Host & Play is a `netMode == 1` client in
    /// C# (A09-0068), so hosting must not pin the background delay: the style
    /// change waits its 30/60 frames like any in-world client.
    #[test]
    fn a09_0242_host_does_not_pin_bg_delay() {
        let server = crate::net::Server::start(0, String::new()).expect("ephemeral bind");
        let mut app = flow_app(None, vec![], vec![]);
        app.menu = None;
        app.front = None;
        app.net = NetRole::Host(server);
        app.scene_metrics.zone_glowshroom = true; // preferred style 9
        app.bg_style = 0; // forest -> not instant-swappable to 9
        app.bg_delay = 0;
        app.bg_instant = 0;
        app.update_bg_visibility();
        assert_eq!(app.preferred_bg_style(), 9, "glowshroom preferred");
        assert_eq!(
            app.bg_delay, 1,
            "host frame accrues the 30-frame wait, not the pinned 1000"
        );
        assert_eq!(app.bg_style, 0, "the style does not snap on the first host frame");
        // Same frame in single-player: identical delay path.
        app.net = NetRole::Off;
        app.bg_delay = 0;
        app.bg_style = 0;
        app.update_bg_visibility();
        assert_eq!(app.bg_delay, 1, "host matches the single-player client delay");
        assert_eq!(app.bg_style, 0);
    }
}

/// A09-0251/A09-0252/A09-0255 — audit-09 MED/LOW wave fix6, M496.
#[cfg(test)]
mod a09_m496_tests {
    use super::*;

    /// A09-0251 — `WorldFile.cs:727`: pre-88 `.wld` files take the old loader
    /// (`:3890-3930`) and never run the Version2 chest fix-ups; the block now
    /// gates `from_wld_with_rng` / `fix_dresser_chests` on `version >= 88` and
    /// sends older files through the raw `from_wld_v1_with_rng`.
    #[test]
    fn a09_0251_pre88_wld_uses_raw_chest_loader() {
        let src = include_str!("mod.rs");
        let start = src
            .find("let world_chests = if sections.from_wld {")
            .expect("chest load block");
        let rel_end = src[start..]
            .find("// The `.trwld`/fresh-world path")
            .expect("end of wld chest arm");
        let block = &src[start..start + rel_end];
        let gate = block
            .find("if sections.version >= 88 {")
            .expect("version gate");
        let v2 = block
            .find("from_wld_with_rng(&sections.data.chests, rngs.global())")
            .expect("Version2 loader");
        let dresser = block
            .find("fix_dresser_chests(&mut loaded, &world)")
            .expect("dresser pass");
        let v1 = block
            .find("from_wld_v1_with_rng(&sections.data.chests, rngs.global())")
            .expect("old-loader chest read");
        assert!(
            gate < v2 && v2 < dresser && dresser < v1,
            "Version2 fix-ups sit behind the >= 88 gate; pre-88 uses the raw loader"
        );
    }

    /// A09-0252 — `LoadChests:2795` prefix re-rolls draw on the live bare
    /// `Main.rand` (`Item.cs:522`); the swap replays the Version2 chest build
    /// on the carried `self.rngs.global()` after the cloud_bg_active roll and
    /// before the `:777` weather counter (`App::new`'s throwaway registry is
    /// discarded). The replay needs the records captured before `App::new`.
    #[test]
    fn a09_0252_swap_replays_wld_chest_prefix_rolls_in_csharp_order() {
        let src = include_str!("mod.rs");
        let start = src.find("pub(crate) fn swap_world").expect("swap_world");
        let body = &src[start..];
        let pos = |needle: &str| {
            body.find(needle)
                .unwrap_or_else(|| panic!("missing replay marker: {needle}"))
        };
        let capture = pos("let replay_wld_chests = sections");
        let rebuild = pos("*self = App::new(");
        let install = pos("self.rngs = carried_rngs;");
        let cloud = pos("-self.rngs.global().next_range(8640, 86400) as f32;");
        let chests = pos("crate::chest::from_wld_with_rng(records, self.rngs.global())");
        let weather = pos("self.cloud_field.weather_counter = self.rngs.global().next_range(3600, 18000);");
        assert!(capture < rebuild, "raw records captured before the rebuild");
        assert!(
            install < cloud && cloud < chests && chests < weather,
            "replay on the carried global stream: cloud roll -> chests -> weather counter"
        );

        // Behaviour: a rejected no-op prefix consumes its re-roll draws from
        // the passed stream (`Keen` on the Wooden Sword 24).
        let rec = tr_core::wld::sections::WldChest {
            x: 10,
            y: 18,
            name: String::new(),
            max_items: 2,
            slots: vec![tr_core::wld::sections::WldChestSlot {
                stack: 4,
                kind: 24,
                prefix: 3,
            }],
        };
        let mut rng = tr_core::UnifiedRandom::new(11);
        let before = rng.peek();
        let chests = crate::chest::from_wld_with_rng(&[rec], &mut rng);
        assert_ne!(rng.peek(), before, "prefix re-roll advanced the live stream");
        assert_eq!(chests[0].slots[0].prefix, 2);
    }

    /// A09-0255 — the crash report's `Evil:` field is the static
    /// `WorldGenParam_Evil` (`WorldGen.cs:4214`, default -1); `LoadWorld` /
    /// `SetAsActive` never overwrite it with the loaded header's evil.
    #[test]
    fn a09_0255_load_crash_context_reports_static_evil_minus_one() {
        let src = include_str!("mod.rs");
        let start = src.find("A09-0255").expect("A09-0255 comment");
        let block = &src[start..start + 700.min(src.len() - start)];
        assert!(block.contains("evil: -1,"), "static WorldGenParam_Evil default");
        assert!(!block.contains("evil: if"), "not the loaded world's header evil");
    }
}

/// A09-0246 — audit-09 MED/LOW wave fix6, M495.
#[cfg(test)]
mod a09_m495_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A09-0246 — `UIWorldSelect.OnDeactivate` (`UIWorldSelect.cs:147-151`)
    /// clears `NewlyGeneratedWorld` when the world card's rename opens the
    /// keyboard (`RenameButtonClick` → `Main.MenuUI.SetState(state)`,
    /// `UIWorldListItem.cs:407-417`); the cancel round-trip keeps it cleared.
    #[test]
    fn a09_0246_keyboard_from_world_select_clears_newly_generated() {
        let mut app = flow_app(Some(FrontScreen::WorldSelect), vec![], vec![]);
        app.newly_generated_world = Some(std::path::PathBuf::from("Worlds/New.trwld"));
        let back = Some(FrontScreen::WorldSelect);
        app.open_keyboard_with_tail(
            ui::keyboard::Request {
                label: ui::keyboard::enter_world_name(),
                initial: "New".into(),
                allow_empty: true,
                max_length: 27,
                context: ui::keyboard::Context::Text,
            },
            back,
            KeyboardTail::WorldRename,
        );
        assert!(
            matches!(app.front, Some(FrontScreen::Keyboard(_))),
            "the rename keyboard opens"
        );
        assert!(
            app.newly_generated_world.is_none(),
            "leaving UIWorldSelect runs OnDeactivate and clears NewlyGeneratedWorld"
        );
        assert_eq!(
            app.front.as_ref().and_then(|f| match f {
                FrontScreen::Keyboard(s) => s.back.clone(),
                _ => None,
            }),
            Some(FrontScreen::WorldSelect)
        );
        app.keyboard_cancel();
        assert_eq!(app.front, Some(FrontScreen::WorldSelect));
        assert!(
            app.newly_generated_world.is_none(),
            "cancel back to the world select keeps the latch cleared"
        );
    }
}

/// A09-0155 — audit-09 MED/LOW wave fix6, M529.
#[cfg(test)]
mod a09_m529_tests {
    /// `swap_world` restores the carried `NamedRngs` (a13-rng-01-2) and then
    /// re-points its `world_seed` at the new world BEFORE any carried-stream
    /// replay draw: otherwise streams first created after the swap (boot
    /// sentinel world has seed 0) would keep seed 0 instead of the world's
    /// seed (`Main.cs:6748`, `:3424`; `WorldGen.cs:11170`).
    #[test]
    fn a09_0155_swap_world_repoints_carried_rngs_to_new_world_seed() {
        let src = include_str!("mod.rs");
        let start = src.find("pub(crate) fn swap_world").expect("swap_world");
        let body = &src[start..];
        let install = body
            .find("self.rngs = carried_rngs;")
            .expect("carried registry install");
        let after = &body[install..];
        let set = after
            .find("self.rngs.set_world_seed(self.world.seed as i32);")
            .expect("swap must re-point the carried registry at the new world seed");
        let cloud = after
            .find("-self.rngs.global().next_range(8640, 86400) as f32;")
            .expect("cloud replay on the carried global");
        assert!(
            set < cloud,
            "world_seed is updated right after the registry lands back"
        );
    }
}

/// AUDIT-5 low-b07 — C0696 / C0697 (low-11).
#[cfg(test)]
mod a5_b07_tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// C0696 — a failed/headless lazy world-sheet repack must not leave the
    /// attempted kinds in `requested_*`; otherwise the next `ensure_world_sheets`
    /// sees `insert() == false`, clears the misses and never retries.
    #[test]
    fn a5_c0696_failed_repack_rolls_back_requested_sheets() {
        let mut app = flow_app(None, vec![], vec![]);
        app.lookups.missing_tiles.insert(65000);
        app.lookups.missing_walls.insert(65001);
        app.ensure_world_sheets();
        assert!(
            !app.requested_tile_sheets.contains(&65000),
            "an unbuilt tile kind must stay retryable"
        );
        assert!(
            !app.requested_wall_sheets.contains(&65001),
            "an unbuilt wall kind must stay retryable"
        );
        // The miss survives the failed attempt so the next frame retries it.
        assert!(app.lookups.missing_tiles.contains(&65000));
        assert!(app.lookups.missing_walls.contains(&65001));

        let src = include_str!("mod.rs");
        let fn_at = src
            .find("pub(crate) fn ensure_world_sheets(&mut self)")
            .expect("ensure_world_sheets");
        let body = &src[fn_at..];
        let err_at = body
            .find("the lazy world-sheet repack failed")
            .expect("failure arm");
        let before_err = &body[..err_at];
        assert!(
            before_err.matches("self.requested_tile_sheets.remove").count() >= 2
                && before_err.matches("self.requested_wall_sheets.remove").count() >= 2,
            "all three failure arms roll back the attempted kinds"
        );
    }

    /// C0697 — the per-tick map/zoom key readers borrow `self.keybinds` /
    /// `self.map_binds` / the active profile in place instead of cloning the
    /// String tables or `.to_vec()`ing the zoom rows every tick.
    #[test]
    fn a5_c0697_per_tick_map_key_readers_do_not_clone_tables() {
        let src = include_str!("mod.rs");
        for (name, next) in [
            ("pub(crate) fn update_map_input(&mut self)", "\n    /// "),
            ("pub(crate) fn update_minimap_zoom_keys(&mut self)", "\n    /// "),
            ("pub(crate) fn update_map_style_keys(&mut self)", "\n    /// "),
            ("pub(crate) fn update_view_zoom_keys(&mut self)", "\n    /// "),
        ] {
            let start = src.find(name).unwrap_or_else(|| panic!("missing {name}"));
            let rest = &src[start..];
            let end = rest.find(next).unwrap_or(rest.len());
            let body = &rest[..end];
            assert!(!body.contains("self.map_binds.clone()"), "{name} clones map_binds");
            assert!(!body.contains("self.keybinds.clone()"), "{name} clones keybinds");
            assert!(!body.contains(".to_vec()"), "{name} copies zoom binds");
        }
    }
}
