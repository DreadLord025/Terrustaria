# Architecture

[Developer guide](README.md) · [Project tree](#project-tree) ·
[Module index](#where-to-look) · [Frame flow](#frame-flow) · [C# to Rust map](PORT_MAP.md)

This page maps the implementation. For task status, see the
[roadmap](ROADMAP.md#task-catalog).

## Project tree

The [workspace](../Cargo.toml) at `47feaed` has five crates. The arrows
below mean **depends on**. Only the binary depends on other workspace crates.

```text
tr-app ──┬──> tr-core       World model, simulation algorithms and file formats
         ├──> tr-content    Texture, font, effect and audio decoding
         ├──> tr-render     GPU resources, sprites, shaders and render targets
         └──> tr-debug      Optional developer panel (debug feature)
```

Manifests: [`tr-app`](../crates/tr-app/Cargo.toml) · [`tr-core`](../crates/tr-core/Cargo.toml) ·
[`tr-content`](../crates/tr-content/Cargo.toml) · [`tr-render`](../crates/tr-render/Cargo.toml) ·
[`tr-debug`](../crates/tr-debug/Cargo.toml)

Much of the game logic still lives in the binary. These are the main entry
points for following a change between `tr-app` and `tr-core`:

```text
crates/tr-app/src/
  main.rs                         Startup and event loop setup
  app/
    mod.rs, flow.rs, session.rs   App, loading, world switching and screens
    loop.rs, clicks.rs            Window events, input and interaction handlers
    frame.rs                      Update clock and frame coordination
    frame/world.rs, frame/draw.rs World phases and scene preparation
    rng.rs, worldgen_job.rs       Named streams and background generation
    netglue.rs, net_apply.rs      Network dispatch and state changes
    saveglue.rs                   Autosave and exit
  world_sim/                      Per-system updates and interactions
  player.rs, npc.rs, item.rs      Entity state and behavior (also projectile.rs)
  render/, menu/, ui/             Scene composition and screens
  sound.rs, audio.rs              Sound rules, voices and music
  net.rs                          Transport and packet codecs
  player_file.rs, persist.rs      Character files and sidecars
crates/tr-core/src/
  world.rs, tile.rs, edit/        World data and edits (see also edit.rs)
  worldgen/, liquid.rs, wiring.rs Generation and world simulation
  lighting/, tile_light/          Light propagation and tile emission
  save.rs, wld/, map/file.rs      Native world, retail world and map codecs
```

## Where to look

Paths start in `crates/tr-app/src/` unless another crate is named.

| If you are working on … | Module |
| --- | --- |
| Bootstrap (world path, Content dir, atlas build, window) | `main.rs` → `app/mod.rs` (`load_world`, `build_atlas_reusing_static`, `App::new`) |
| winit event loop, input routes, redraw pump | `app/loop.rs` |
| Update clock, world phases, draw and benchmark | `app/frame.rs` → `app/frame/world.rs` and `app/frame/draw.rs` |
| Named random streams | `app/rng.rs` (`NamedRngs::stream`); `app/mod.rs` (`swap_world` carries the live registry across worlds) |
| HUD clicks, inventory stack moves, legacy `Action` dispatch | `app/clicks.rs` |
| Front-end UIState screens (character/world select + create, virtual keyboard) | `app/flow.rs` (+ `ui/char_select.rs`, `ui/world_select.rs`, `ui/char_creation.rs`, `ui/world_creation.rs`, `ui/keyboard.rs`, `ui/uistate.rs`, `ui/save_list.rs`) |
| Legacy menu (`Main.DrawMenu`): settings, multiplayer, confirms, credits | `menu/` — `mod.rs` (items/state) + `pages.rs` (rows) + `actions.rs` (semantics); `app/settings_ui.rs` |
| Simulation order and subsystem clocks | `app/frame/world.rs` (`update_world_frame`); `world_sim/step.rs` (`FixedStepper`) and the individual `world_sim/` systems |
| Sky, sun/moon, clouds, surface background stack | `render/sky.rs`; style transitions in `biome.rs` |
| Underground backgrounds | [`render/bg.rs`](../crates/tr-app/src/render/bg.rs) → `bg_styles.rs` (cavern layers); [`render/sky.rs`](../crates/tr-app/src/render/sky.rs) → `underworld_bg.rs` (Underworld layers). Both use `bg_target.rs`. |
| Tile/wall pass, liquids draw, entities, tree foliage, debug overlay | `render/{tiles,liquids,entities,foliage,debug}.rs` |
| Player physics / collision | `player.rs`, `collision.rs`, `mount.rs` (the mount data table + state); the 60 Hz tick in `world_sim/player.rs` |
| Minecart riding (rails/boost/ramp/sparks) | `minecart.rs`, `player.rs`, `world_sim/player.rs`; sparks update in `app/frame/world.rs` (`dust_phase`) and draw in `app/frame/draw.rs`. |
| NPCs, spawning, projectiles | `npc.rs` (+ `npc/data.rs` — the static data tables: `SlimeVariant`/`SlimeStats`, `PumpkinDefaults`, the `NpcKind` lookup impl (protocol ids, sounds, sizes, frames, stats), the net-id resolvers; S1-G-1 data split, re-exported from `npc`), `npc_buffs.rs` (NPC buff storage + the DoT tick), `spawner.rs`, `projectile.rs` (pool + AI arms; the data tables in `projectile/data.rs` — kind consts, `proj_data` rows, yoyo/flail tables, summon consts, `proj_frames`; S1-G-1 split A, re-exported from `projectile`) (+ `world_sim/{npcs,projectiles}.rs`) |
| Items, drops, inventory slots | `item.rs`, `itemdata.rs` (generated — 6196 rows), `registry.rs` (accessor surface), `variants.rs` (ItemVariants), `inv.rs`; drop tick in `world_sim/items.rs` |
| Lighting and tile light seeding | `tr-core/src/lighting/`, `tr-core/src/tile_light/` |
| Gores: the pool, `NewGore`, the `Update` walk | `tr-core/src/gore.rs`, `gore_id.rs` (`GoreID.Sets`); the collision seam in `gore_seam.rs` (App); `gores_phase` in `app/frame/world.rs` |
| Liquids: flow sim, draw cache, waterfalls | `tr-core/src/liquid.rs`, `liquid_draw.rs`, `waterfall/` |
| Tile objects: the registry, placement, the KillTile cascade | `tr-core/src/tileobject.rs`, `tr-core/src/edit.rs`; the drop resolution in `world_sim/editing.rs` |
| World generation | `tr-core/src/worldgen/` |
| World, character and map saves | `app/saveglue.rs`, `persist.rs`, `player_file.rs`; `tr-core/src/save.rs`, `wld/mod.rs`, `wld/sections/`, `map/file.rs`, `binio.rs` |
| Multiplayer | `net.rs`, `app/netglue.rs` (receive/send), `app/net_apply.rs` (state changes), `app/clicks.rs` (`start_hosting`) |
| Settings / `config.json` | `settings.rs` (keys/defaults/parse/save, read once in `main.rs` and threaded into `App`/`Menu`), `app/settings_ui.rs` (the `TR_UI` presets + `apply_settings`) |
| Rain and storms | `rain.rs` (field + draw), `world_sim/weather.rs` (the 60 Hz tick) |
| Audio | `audio.rs`, `sound.rs` |
| Fullscreen map / minimap | `map.rs` (app), `tr-core/src/map/`, `ui/minimap.rs` |
| HUD drawing (hotbar, hearts, inventory, tooltips, crafting, boss bar) | `ui/` — see `docs/UI.md` |
| `TR_*` env flags | `env.rs` (2026-11-09, REFACTOR-env) — one named accessor per pin, `OnceLock`-resolved; `TR_SUNDIAL`/`TR_MOONDIAL` stay live reads (the env-mutating tests) |

## Crates

The November 2026 refactor split `main.rs` and `menu.rs` into subsystem
modules, free functions and `impl App` blocks. The inventory below preserves
the rationale and source mappings. Counts, line numbers and statements about
outstanding work belong to the revisions that recorded them.

### `tr-core` — data & formats

- `binio.rs` — the shared little-endian cursor (`Reader`/`Writer`, `BinaryReader`-shaped:
  `Option`-returning primitives that hold the cursor on a short read, 7-bit-prefixed
  strings). It absorbed the three hand-rolled readers of `save.rs`/`wld/mod.rs`/`map/file.rs`
  and the app-side `.trwld` header probe (`ui/save_list.rs`); each parser converts `None`
  into its own error type in one place.
- `tile.rs` — `Tile`, 12 bytes: `kind: u16, wall: u16, frame_x: i16, frame_y: i16,
  liquid: u8, flags: u8, meta: u8, wall_frame: u8`. `meta` packs slope (3 bits) and paint
  (5 bits); `wall_frame` packs the wall autotile column (4 bits) and row (3 bits). Accessors
  keep the public API readable and the on-disk `.trwld`/`.wld` fields unchanged.
  (12 B/tile vs. the managed `Terraria.Tile` object.)
- `world.rs` — row-major `Vec<Tile>`, bounds helpers, spawn scan, memory accounting,
  `frame_important` (the save's tile-frame-important bitset).
- `wld/` — the sectioned `.wld` reader **and writer** (see `ANALYSIS.md`): `mod.rs`
  holds the framing (the pointer table, `load_with_sections`, `save`/`to_bytes`) and
  `sections/` holds one file per section in `SaveWorld_Version2` order — `header`,
  `flags`, `tiles` (sections 0-2) then the eight section lanes (chests, signs, npcs,
  tile-entities, pressure-plates, town-rooms, bestiary, creative-powers), each with
  `read`/`write` plus the world-facing halves the app glue calls. The app side lives
  in `app/mod.rs` (`load_world`, `App::new`'s C#-order glue) and `app/saveglue.rs`
  (`save_world`'s extension dispatch).
- `save.rs` — native `.trwld`: magic/version/seed/header, `frame_important` table, and
  per-row RLE of the 12-byte `Tile`. Default path
  `Documents/My Games/Terrustaria/Worlds/Terrustaria.trwld`; saves are written to a
  temporary file and renamed.
- `framing.rs` — autotiling: a port of `WorldGen.TileFrameCosmetic` (block frames) and
  `Framing.WallFrame` (wall frames). See `ANALYSIS.md#autotiling`. Both passes run in
  128-row bands on Rayon: frames depend only on kinds/flags/slopes (never on other frames),
  so the immutable world is shared and results are copied into the tiles afterwards.
- `tiledata/` — **generated** (do not edit) by `tools/GenTileData`, split into `sets.rs`
  (the `TileID.Sets.*` / `Main.tile*` bitsets), `emissive.rs`, `merge.rs` (the 2 228-pair
  directed merge relation — the bulk of the output) and a hand-written `mod.rs` with the
  re-exports and `TILE_COUNT`/`WALL_COUNT`. `mapdata.rs` re-exports the canonical counts.
- `map/` — the world map data model: `mod.rs` (`MapTile`, map colours entry points,
  create/update/reveal), `colors.rs` (the generated `MapHelper` colour tables —
  `tools/gen_map_colors.py`), `option.rs` (the 540-line `GetTileBaseOption` port with
  ~25 `// MapHelper.cs:NNNN` anchors), `file.rs` (the `.map` v326 byte layout over
  `binio`).
- `lighting/` — `mod.rs` owns `LightMap` and the `LightEngine` trait (the seam, below);
  `params.rs` the `LightMode`/`LightStyle` descriptors and `LightParams` (the four
  original modes, `GlobalBrightness = 1.2`, 9/4-slice block smoothing via
  `LightMap::slice9`/`quad4`); `blur.rs` the two-pass, four-sweep carried-max blur and
  the tile-medium masks. `LightMap::compute(rect)` seeds each tile like `TileLightScanner`
  (surface, hell, wall, emissive, liquid) and blurs them. Surface light seeds up to each
  column's own first solid tile (`World::column_surface`), which keeps hills above the
  average `worldSurface` in sunlight. The finished map is cached by rect, sky colour,
  hell glow, flicker and `World::revision`. `legacy.rs` (S1-E-19 wave A) is the
  additive `LegacyLighting` port — the White/Retro/Trippy engine (`LegacyLighting.cs`):
  the renderCount cycle, the scanner reseed, the per-mode swipes; the frame driver
  (`app/frame/draw.rs`) selects it by the lighting-mode setting and publishes its
  presented colours into the shared `LightMap` (`present_legacy`), leaving the modern
  Color compute untouched.
- `tile_light/` — the per-type light seeding: `mod.rs` (the surface/hell/wall entry
  points), `palette.rs` (`FastRandom`, torch/hsl/paint colour maths), `scanner.rs` (the
  case-for-case port of `TileLightScanner.ApplyTileLight`, 147 top-level cases).
- `liquid.rs` — `LiquidSystem`: the original `Liquid.UpdateLiquid`/`Liquid.Update` port.
  A bounded active list (`maxLiquid = 25 000`) plus a membership bitset stands in for
  `Tile.checkingLiquid`; every 30 Hz call pumps one tenth of the list. Each cell falls
  into the cell below and levels out with up to six horizontal neighbours (the same
  averaging and edge rules as the C#), and entries retire after eight quiet passes.
  `add_water` mirrors `AddWater` + the `LiquidBuffer` overflow queue — including the
  5-tile border guard, the grate-546 carve-out and the inline liquid-death kill
  (`Liquid.cs:1163`/`:1183-1206`, W4-g45 round 2; the death checks ride the
  `tileobject` Tile-overload seam); block edits call `wake_around` so a broken dam
  starts flowing immediately.
- `liquid_draw.rs` — `LiquidRenderer.InternalPrepareDraw`: visible liquid levels
  (including seepage into empty cells), edge walls, `FrameOffset`, the source rectangle,
  waterfall-fade opacity, `IsSurfaceLiquid` and the half-brick visibility rule. The app
  consumes the records twice (`Main.DrawLiquid(bg)`), so this module is pure world logic.
- `waterfall/` — `WaterfallManager`: `mod.rs` (`FindWaterfalls` — the 30-tick rescan
  around the view, half-brick spouts plus the 196/460/717 fountain tiles,
  lava/honey/shimmer kinds — and the frame counters) and `draw.rs` (`DrawWaterfall`, the
  per-row geometry walk, `GetAlpha`/`StylizeColor`, the 28 `Waterfall_*` sheets, per-tile
  light tint). The former `LiquidKindChecks` trait artifact is now the free function
  `any_liquid_kind`. It emits `WaterfallDraw` quads in world pixels; the app turns them
  into sprites.
- `worldgen/` — the pass-pipeline generator over `WorldGen`'s shape: `mod.rs` (GenOptions +
  the orchestrator; `generation_is_reproducible_for_a_seed` pins the port's own
  reproducibility — a same-binary replay-pair, not C# fidelity), `pipeline.rs` (the M5-GEN-1 scaffold — `VANILLA_CHAIN`'s vanilla
  declarations as the model, `EXECUTED_PIPELINE`'s 44 steps as the byte contract,
  `Streams`/`GenVars`/`boot_statics`; `Streams::pass_rng(name)` =
  `Rng(seed ^ fnv1a64(name))` is every faithful pass's own stream), `config.rs` (the
  verbatim embedded `WorldBuilding` config JSON), `world_hash.rs` (the `HashWorld` FNV
  port, the world constants pinned), `noise.rs` (the xorshift `Noise`/`Rng`, byte-exact
  with `wind.rs`), `terrain.rs` (height-noise surface + spawn plateau, grass/dirt/stone/
  ash layers, hill slopes, the `Layers` quartet), `tile_runner.rs` (the `TileRunner` port
  — the velocity walker with the mud-wall/liquid/kind-59 branch groups), `caves.rs`
  (noise cave fields + walls + the faithful `OresAndShinies` ore bands), `liquids.rs`,
  `surface.rs` (snow biome, desert band, trees, flora), `biomes.rs` (the faithful
  `JunglePass` + `MudCavesToJungleGrass` + `DirtToMud` + `plan_spans`; the shape-level
  mushroom/granite-marble/dungeon), `evil.rs` (the verbatim `CorruptionAndCrimson` + the
  chasm/crimson walker family), `biome_detail.rs` (the ocean caves, fragile ice, the
  faithful underground jungle trees, wet jungle, the plants arms, muds walls, vines),
  `structures.rs` (shrines/chests/altars/pyramids/pots, hives/hell forts), `temple.rs`
  (the faithful `LihzahrdTemple` placement search + the shape-level shell),
  `mini_biomes.rs`, `islands.rs`, `living_trees.rs`; deterministic for a seed, the
  fidelity rows in `ANALYSIS.md`.
- `tree.rs` — `TileDrawing.DrawTrees` data: 20×20 trunks on the 22 px `Tiles_5` grid,
  marker detection (`frameX` 22/44/66, `frameY >= 198`), biome sheet sections, and the
  foliage style/size table used to place `Tree_Tops_*`/`Tree_Branches_*` sprites.
- `growth.rs` + `growth/trees.rs` + `growth/grass.rs` + `growth/decorations.rs`
  + `growth/herbs.rs` + `growth/pumpkins.rs` — the `WorldGen.UpdateWorld` runtime
  growth ticks (vines/moss, shells, the dispatchers).
  S1-K-3 split out the tree-growth family into `growth/trees.rs` (`grow_tree`,
  `attempt_grow_tree_from_sapling`, the `GrowTreeSettings` profiles +
  `try_growing_tree_by_type`/`grow_tree_with_settings`, `grow_palm_tree`,
  `empty_tile_check`, the tree-invalidity kill) — verbatim move, public seams
  re-exported from `growth`. S1-K-3b split out the grass/spread family into
  `growth/grass.rs` (`update_world_grass_growth`, `spread_grass`,
  `moss_conversion`/`grow_moss_arm`, the M5-SPREAD-1 wall block —
  `convert_wall_by_case`, `spread_grass_walls`, `spread_desert_walls`) —
  verbatim move, public seams re-exported from `growth` (code-only mode,
  byte-proof, cargo gate deferred — ANALYSIS "S1-K-3b").
  S1-K-3c split out the decorations family into
  `growth/decorations.rs` (`check_cat_tail`/`grow_cat_tail`,
  `grow_check_seaweed`, `grow_web`, `plant_dye`/`place_dye`,
  `try_growing_abigails_flower` + helpers and their 12 tests) — verbatim
  move, public seams re-exported from `growth` (ANALYSIS "The decorations
  split (S1-K-3c)").
  S1-K-3d split out the herbs family into
  `growth/herbs.rs` (`TILE_ALCH`, `alch_seed_skips`, `grow_alch`, `WeatherCtx`,
  `is_alchemy_plant_harvestable`/`is_harvestable_herb_with_seed` + their 5 tests) —
  verbatim move, public seams re-exported from `growth`, no visibility seam
  (ANALYSIS "S1-K-3d").
  S1-K-3e split out the pumpkin family into
  `growth/pumpkins.rs` (`place_pumpkin`, `grow_pumpkin`, `halloween_pumpkins`
  — the M5-SEED-2 holiday sweep + its two helpers) — verbatim move, public
  seams re-exported from `growth` (code-only mode, byte-proof — ANALYSIS "S1-K-3e").
- `tileobject.rs` — the `TileObjectData` placement machinery: `TileObject.CanPlace`/
  `Place` (`can_place`/`place`), the `CustomPlace` routing gate
  (`custom_place`/`routes_through_tile_object`), and the shared tile sets
  (`TILE_CUT`, `TILE_TABLE`, `IS_A_DRIP_TILE`, `IS_VINE`). The registry DATA is
  **generated** (S1-F-7 wave A): `tileobject/registry.rs` (do not edit) by
  `tools/GenTileObjectData/gen.py`, which interprets `TileObjectData.Initialize`
  (`TileObjectData.cs:2110-5014`) 1:1 — all 389 registered tiles (604 defs) with
  geometry/anchors/styles/alternates/sub-tiles, plus the `Main.tileFrameImportant`
  and `KillTile_GetItemDrops` empty-group tables. See `ANALYSIS.md#s1-f-7-wave-a`.
- `edit.rs` — single-tile break/place: preserves the wall, bumps the revision, marks the
  chunk, recomputes the column surface and re-frames a 5×5 neighbourhood
  (`framing::reframe_area`), so edits do not need a full-world framing pass. The
  tile-placement family lives in `edit/place.rs` (S1-K-4, extracted verbatim):
  `place_tile`, `place_item_tile` (incl. the seed `PlaceAlch` branch and the
  planter box 380), re-exported at `edit::` so every caller seam is unchanged.
  Breaking runs the per-type KillTile cascade (`check_object`'s arms —
  doors, chair, bench, chest, `check_3x2`, sunflower, pot, piles, alch, on-table) behind
  `kill_tile`, whose `TileKill` contract carries the drops and the pot/herb/pile loot
  events out to the app. The three `CanKillTile` break refusals (`can_kill_tile`) gate
  the app's break sources — the mining tick, `break_tile`, the replicated break and
  explosions.
- `edit/wall.rs` (S1-K-4 round 2) — the background-wall edit family moved verbatim
  out of `edit.rs`: `break_wall` (`WorldGen.KillWall`), `place_wall`
  (`WorldGen.PlaceWall`) and the `after_wall_edit` hook (revision bump + chunk mark
  + `framing::reframe_area(_, _, 2, true)` — no column-surface recompute). Both fns
  are re-exported from `edit`, so `edit::break_wall`/`edit::place_wall` callers are
  unchanged; behaviour frozen (world-hash pins + edit tests green).
- `edit/kill.rs` (S1-K-4 round 3) — the KillTile destruction cascade moved verbatim
  out of `edit.rs`: `kill_tile`/`square_tile_frame*`/`actuation_square_frame`, every
  `check_*` arm, `solid_tile`/`solid_tile2`/`remove_tile`, `can_kill_tile`, the event
  records (`TileKill`/`ObjectDrop`/`PotEvent`/`HerbEvent`/`PileLootEvent`/`TreeDropEvent`)
  and the `KillTile_PlaySounds` table (`kill_tile_sound`/`KillSounds`/`SoundCue`/
  `pot_break_sound`), plus 65 tests. All pub seams re-exported at `edit::` (the
  `pub(crate)` helpers via `pub(crate) use`), so every caller is unchanged; the shared
  helpers (`touch`/`after_edit`/`liquid_flags`/`is_locked_door`/`ALCH_SOILS`) stay in
  the parent. Byte-proven against `origin/main` in code-only mode (no compiler
  invoked); build/test verification deferred to the merge gate — ANALYSIS "The
  kill-cascade module split (S1-K-4 round 3)".
- `torch.rs` — `WorldGen.CheckTorch`: the attachment frame of every torch (`frameX` 0
  standing/wall, 22 on a left support, 44 on a right support, 66 preserved for the tall
  variant) and its removal when nothing holds it. Called from `edit::place_tile` and from
  `reframe_area`, like `WorldGen.TileFrame`.
- `sky.rs` — `Main.SetBackColor`/`DrawSunAndMoon` maths: the sky tint ramps,
  `ApplyColorOfTheSkiesToTiles`, the celestial-body arc/scale/phase/rotation,
  `moon_type`/`moon_phase`.
- `wind.rs` — the wind walk (`windCounter*`), with a deterministic `Main.rand` stand-in
  whose xorshift core is byte-exact with `worldgen`'s.
- `drawdata.rs` — per-type tile draw metrics (`GetTileDrawData`).
- `localization/` — `Terraria.Localization` core: `mod.rs` (`LocalizedText`,
  `LanguageManager`), `culture.rs` (`GameCulture`, the twelve shipped cultures),
  `format.rs` (`VariableText` `{Name}`/`{?Name}`/`{$Key}`, `format_net` for
  `string.Format`), `json.rs` (the trailing-comma-tolerant loader for the shipped
  `Terraria.Localization.Content.<culture>.*.json`). Not yet wired into the UI.

### `tr-content` — asset decoding

[`lib.rs`](../crates/tr-content/src/lib.rs) exposes the XNB, compression,
texture, font, effect and sound decoders. The application selects content;
the decoder crate does not own the device, the live atlas or the world.

### `tr-debug` — the F3 developer workbench

- `lib.rs` — panel **state**, **layout**, **hit-testing** and the `Event` intent
  vocabulary. It deliberately imports no game type: `tr-app` is a binary crate, so
  the dependency runs `tr-app → tr-debug`, never the reverse. The host supplies the
  rows, draws through `Layout`, and applies an `Event` to its own state.
- Compiled only with the Cargo feature `debug` (`tr-app/Cargo.toml`, default OFF):
  `cargo build --release` links neither the crate nor `debug_panel.rs`.

### `tr-render` — GPU

- `gpu.rs` — wgpu 30 instance/device/surface. Backend defaults to **Vulkan**
  (`TR_BACKEND=dx12|gl` to override), `COPY_SRC` enabled for screenshots, HighPerformance
  adapter, 8192 max 2D texture dimension.
- `atlas.rs` — skyline bottom-left packer (S1-G-12b; the caller passes
  `max_width = 8192`, `app/mod.rs:4692`). Sheets are sorted tallest-first
  (stable, input-order tie-break), packed with 2 px padding; the layout
  is a pure function of the input list. Each sheet also gets a **plain frame**: a fully opaque
  16×16 frame with the most uniform border, used for tiles whose frames are not stored.
  Wall sheets are laid out on a different grid (36 px stride, 8 px inset) — encoding this in
  `SheetLayout` was required for correct wall rendering.

  **Multi-page + lazy-load contract (W4, documented not implemented —
  `docs/research/113-atlas-repack-plan.md` is the merger's spec, SEALED
  §1-17; §17.5 is the FINAL 7-step merger bible).** The
  merged W4 sheet union (707 names at the SEAL re-extraction, §17 —
  630 pushed + d42's 29 NO-PACK forecast + the deferred/forecast census)
  overflows the 8192 strict-GPU bound
  by AREA alone (81.8 Mpx → 9993 px lower bound), so the atlas becomes
  a D2 ARRAY: `SheetRect` gains `page: u32`, `Atlas` gains
  `pages: Vec<AtlasPage>`, `build_ref` packs skyline-unbounded then
  boundary-splits at 8192 (rects entirely under the cap keep page 0;
  the tail re-packs page 1, recursively). Measured (SEAL): eager union
  pages 8190/2135 (630 pushed) / 8191/2377 (worst + d42 forecast + d125
  deferred). The font
  array (`font_atlas.rs`, `sprite.wgsl:256`
  `sample_tex` layer select) is the landed precedent; the main-atlas
  layer encoding is layer-range (`layer < MAIN_PAGE_COUNT` = main
  page, above = font) with the offset applied at the single
  `push_font_glyph` chokepoint. **BG style sheets AND NPC sheets are
  per-world lazy pages, NOT union members**: the C# registers all 344
  `Background_*` + 14 `Underworld` assets `DoNotLoad`
  (`AssetInitializer.cs:239-242`, `:390-393`; only 0/49 eager) and
  `Main.LoadBackground` (`Main.cs:59039-59074`) fires per DRAWN layer;
  ALL `TextureAssets.Npc` entries are `DoNotLoad` too
  (`AssetInitializer.cs:127-129`) and `Main.LoadNPC`
  (`Main.cs:59084-59090`) fires per DRAWN NPC via `SetFrameSize`
  (`NPC.cs:66663`). The port's
  `load_world_sheets` bg arm (already per-world for the five owned
  families, `assets.rs:172-205`) extends to the rolled forest/snow/
  desert/ocean/cavern/underworld sets and packs them as FRESH pages
  after the union (realistic world: +1 page 7448 px; adversarial
  worst: +2 pages 8135+2138; the all-styles corpus is 200.7 Mpx and
  must never load whole); the NPC rows leave the eager
  `STATIC_SHEET_NAMES` pack (269 rows today, `assets.rs:239`) and join
  the same per-world half via `texture_net_id` (research/113 §10/§13/§17:
  the lazy union shrinks to ONE page 7256-7423 px (+Glow_362 7447),
  the per-world NPC set is one own page — fresh 1668 / long-lived
  2152 / bestiary-opened 2566 px (post-merge roster: 2728 / 3286 px);
  the `npc_tex` packing audit
  `entities.rs:444` re-points from the static const to the world set;
  Item/Projectile/Gore stay eager
  supersets, 13.7 Mpx combined, the E-4b precedent).
  `MAIN_PAGE_COUNT` is therefore a RUNTIME
  uniform (`atlas.pages.len()`), not a compile-time constant — the
  page count varies by world. The world-swap rebuild
  (`app/mod.rs:4642-4705`, static half cached) is the lazy-load seam;
  the rolled-set-at-world-load superset keeps the atlas immutable
  during play (no mid-frame re-pack, G6 cache untouched). Realistic
  total: 3 pages ~537-595 MB atlas, adversarial 4 pages ~650-688 MB
  (research/113 §15/§17.4); the FULL GPU texture stack adds the 268.4 MB
  font array (4 BC2 layers, measured) + 127.1 MB render targets =
  ~932-990.5 MB realistic / ~1046-1083 MB adversarial, min-spec 2 GB
  VRAM (wgpu exposes no total-VRAM limit; the per-texture 8192² bound
  is the hard floor, every page ≤268.4 MB by construction). The g72
  underworld stack has a second escape: draw its 5 rolled sheets as
  standalone textures into the d69 `targets.rs` screenTarget family
  (the C# draws them outside the tile atlas, `Main.cs:52687-52691`),
  costing ≤49 MB instead of +1717 atlas px. The g31 table-pass lane
  owes a `Glow_362` load (288×270, NOT in f15's `GLOW_SHEET_NAMES`,
  +24 px on the SEAL lazy worst union 7423→7447 — the retire's +8 was
  the 562-union ordering, research/113 §16.3/§17.4).
- `sprite.rs` — one instanced pipeline, three ranges per frame (always-rebuilt
  back/background, cached world, UI), one bind group per range:

  ```
  SpriteInstance { pos: vec2, size: vec2, uv0: vec2, uv1: vec2, color: vec4,
                   rot: f32, paint: f32, dye: u32, layer: u32, clip: vec4,
                   blend: u32 }  // 84 B
  ```

  `clip` is the per-instance scissor rect (`clip.rs::NO_CLIP` when unclipped;
  `push_clip`/`pop_clip` intersect nested rects) — the UI batch is one draw call,
  so `OverflowHidden` (`UIElement.cs:199-238`) is a fragment `discard` rather than
  device scissor state (ANALYSIS "UI list clipping and the ∞-height parent").
  `blend` is the blend-batch tag (`sprite.rs::BlendMode`, S1-G-3): 0 = the
  alpha-blend default, 1 = `BlendState.Additive`, 2 = the custom
  ReverseSubtract "multiply" state (`Main.cs:27462-27470`) — the C#'s
  `End()`/`Begin(blendState)` pairs around `DrawProj_LightsBane`
  (`Main.cs:27457-27494`) become contiguous blend runs inside a range.

  Two instance ranges share one ring buffer: `world` (camera transform) and `ui` (screen
  space), written as two `write_buffer` calls and drawn as 2 instanced calls of 6 vertices —
  the scene renders through up to 6 draw calls (the background, world, world-fx, map-back, map and UI instance buffers — 3 + 3 under the split post path, with 1..4 filter passes on top; `sprite.rs::PASS_BUFFERS`). S1-G-3 splits a range into one draw per contiguous blend run, so a frame carrying the Lightsbane multiply/additive batches costs up to 8 (the world-fx or UI range holds three runs); an all-alpha frame keeps the 6. The ring has three buffers so a frame never rewrites
  memory the GPU may still be reading. An 8×8 bitmap font (`font8x8`) is baked into the
  atlas for the debug overlay; a 4×4 white block provides solid-colour quads.
- `sprite.wgsl` — `world = pos + rot(corner*size)`, then `(world - cam) * zoom + screen/2`
  → NDC with a flipped Y (world Y grows downward). Alpha-blended, `discard` on a < 0.01.
  The tint is **pre-linearised** (`pow(color.rgb, 2.2)`) before multiplying the sRGB-decoded
  texture: XNA's `Color * Color` is a byte multiply on gamma-encoded values, so multiplying
  linear light would wash the scene out. The extra `rot` attribute rotates a sprite around
  its top-left corner (`SpriteBatch.Draw` origin zero); it is 0 for every existing pass, so
  their output is bit-identical, and rain uses it for the original slanted drops.

### `tr-app` — application

[`main.rs`](../crates/tr-app/src/main.rs) resolves the initial world or lobby,
loads the world and content, prepares the atlas and audio, constructs `App`
and runs the event loop.

- **`app/`** — the `App` struct, the port of `Terraria.Main`'s instance
  state. `mod.rs` holds the struct, the startup assembly and the `impl App` glue with no
  submodule (sim delegates, front-screen openers, keyboard tails); `loop.rs` the winit
  `ApplicationHandler` (`resumed`, `window_event`, `about_to_wait`); `frame.rs` the frame
  orchestrator with `frame/world.rs` and `frame/draw.rs` (see [frame flow](#frame-flow));
  `flow.rs` the front-end flow (below); `clicks.rs` the HUD/menu click
  handling; `session.rs` the creation tails and erase handlers; `settings_ui.rs` the
  `TR_UI` presets and immediate settings apply; `netglue.rs` the network pump;
  `saveglue.rs` the autosave and map write/load.
- **`render/`** — world-drawing passes called from
  `app/frame/draw.rs`: `sky.rs` (the sky gradient, stars, sun/moon arc, clouds, the
  `DrawSurfaceBG` biome layer stack and its cross-fade), `bg.rs` (the `Main.DrawBackground`
  family: surface transition, dirt sheet, underworld black box, rock, magma — with the
  shared `PassPrologue`), `bg_styles.rs` (cavern style selection, sheet table and
  `ugBackTransition` step), `bg_target.rs` (capture and display helpers, including
  `ug_crossfade_tint` and `push_underworld_layer`), `underworld_bg.rs` (Underworld
  parallax geometry), `tiles.rs` (the tile/wall/slope loop + the sunflower's
  special sway pass and its own wind counter), `liquids.rs` (the two
  `Main.DrawLiquid(bg)` passes), `entities.rs` (player/NPC sprite composition, held item,
  the map head icon), `foliage.rs` (tree canopies/branches), `debug.rs` (the overlay and
  the screenshot capture).
- **`world_sim/`** — simulation systems: `step.rs` (`FixedStepper`, a reusable
  accumulator type, not a single shared clock), `player.rs`, `npcs.rs`, `items.rs`,
  `projectiles.rs`, `editing.rs` (mine/place/walls) + `editing/wiring.rs` (S1-K-4d: the
  actuation/wire tool family — wrenches/cutter/Actuator/Actuation Rod, moved verbatim,
  `use_wiring_tool` re-exported from `editing`), `clock.rs` (`Main.time`, day/night),
  `liquids.rs`, `weather.rs`, `camera.rs`.
- **`menu/`** — the immediate-mode `Main.DrawMenu` port: `mod.rs` (the `Menu` state, item
  hit tests, slider drag), `pages.rs` (each screen's row list and `Page::layout`
  constants), `actions.rs` (the `Action`/`Toggle`/`Act` semantics the App dispatches).
  See `docs/UI.md`.
- **`ui/`** — the in-game HUD and the modern UIState screens (~15.5 k lines). In-game
  panels: `resources.rs`, `cursor.rs`, `tooltip.rs`, `slot.rs`, `inventory.rs`,
  `chrome.rs`, `minimap.rs`, `bars.rs`, `crafting.rs`. Front-end screens: `uistate.rs`
  (the `UIElement`/`UITextPanel`/spliced-panel kit), `cards.rs`, `char_select.rs`,
  `world_select.rs`, `char_creation.rs`, `world_creation.rs`, `keyboard.rs`,
  `save_list.rs`. Shared: `text.rs`, `panel.rs`, `color.rs`, `sliders.rs`, `resources.rs`.
  Framework halves of `UIElement`/`UserInterface` (2026-11-08, M7-UI-1):
  `uistate.rs` (the layout pass + the element draw kit, incl. `resolve_in_list`
  for the `UIList` ∞-height parent), `pointer.rs` (the
  `UserInterface` pointer machine — press/release → click/`DoubleClick`, the 500 ms
  window, the 200 ms state-change disable), `framework.rs` (the `GetElementAt`
  back-to-front hit order over a flat element list, with `Element.viewport` for
  the clipped-ancestor rule), `select_hit.rs` (the element
  ids the two select screens' hit order needs).
- Leaf modules kept at the crate root: `player.rs` (the physics body and draw state),
  `collision.rs` (`Collision.cs` port), `minecart.rs` (the track state machine +
  wheel sparks), `mount.rs` (the `MountData` ground table, the `MountState` core, the
  animator), `npc.rs`, `spawner.rs`, `projectile.rs` (+ `projectile/data.rs`, the
  verbatim data half: kind consts, `proj_data`, the yoyo/flail tables, the summon
  constants and `proj_frames` — re-exported through `projectile`),
  `item.rs` (drops + `ItemSlot`/`HOTBAR`/`INV`), `biome.rs` (the camera-following
  biome probes and `Main.CalculateWaterStyle`/`DrawBG` style transitions), `rain.rs`,
  `map.rs`, `net.rs`, `persist.rs`, `settings.rs`, `registry.rs`, `assets.rs`,
  `audio.rs`, `sound.rs`, `inv.rs`, `env.rs` (the `TR_*` pin accessors).

Player simulation details (20×42 AABB, fixed 60 Hz, gravity/step/collision, survival
mechanics), NPC AI, projectiles, editing and weather behaviour are described in
`ANALYSIS.md` (they did not move — only their tick entry points moved into
`world_sim/`).

## C# seams

The three interfaces the refactor introduced, each mirroring a C# abstraction:

| C# | Rust | Notes |
| --- | --- | --- |
| `Terraria.UI.UIState` (the modern menu screens) | `app/flow.rs`'s `FrontScreenBehaviours` | implemented for the `FrontScreen` enum; per-screen `header`/`draw`/`click`/`key` overrides replace the App-sized match arms. `FrontScreen` stays the state carrier (`App.front`, one variant live at a time — the single-mode invariant of `Main.menuMode`) |
| `Terraria.Graphics.Light.ILightingEngine` | `tr-core/src/lighting/mod.rs`'s `LightEngine` | the renderer/simulation only ever call `get_area`/`get_color`/`compute`; `LightMap` is the built-in engine behind the trait, the way the C# constructor accepts any engine. `Rebuild`/`AddLight`/`Clear` have no counterpart — the per-frame light list does not exist in this port |
| `Main.DrawBackground*`'s shared prologue (`bgStartX`/`bgLoops` + the half-tile source jitter) | `render/bg.rs`'s `PassPrologue` | one `pass_prologue` helper so the five underground passes cannot drift apart — the same shape the C# repeats verbatim per pass |

## Frame flow

The following is the live in-world path at `47feaed`, not a claim that every
phase matches the original. A redraw request, an accepted update and a world
step are three different events.

1. [`window_event`](../crates/tr-app/src/app/loop.rs) routes input and
   handles `RedrawRequested`. In [`frame`](../crates/tr-app/src/app/frame.rs),
   `banked_update_step` can return before the update and draw. Screenshot,
   benchmark and test modes take different clock paths.
2. On an accepted update, `frame_head` runs the autosave clock. Outside
   capture, `poll_net` and `net_interp_tick` run before the world branch.
   Menu, focus and capture state determine whether that branch runs.
3. [`update_world_frame`](../crates/tr-app/src/app/frame/world.rs) handles
   input, music and animation before the pause and step gates. An allowed
   step runs players and item use, NPCs, gore, projectiles, drops, dust,
   floating text and time. Wiring, tile entities, lunar events, liquids and
   growth run only off the client path. Network sync follows the world work.
4. The camera and scene have a step-gated tail. `map_phase` sits outside
   that gate. `draw_half_pre_snapshots` advances background transitions and
   the draw-time camera. [`draw_region`](../crates/tr-app/src/app/frame/draw.rs)
   checks `WorldFrameKey`, composes the scene and UI and submits through
   [`tr-render`](../crates/tr-render/src/sprite.rs). Some draw-time effects
   still consume random numbers; drawing is not a pure read today.

## Design decisions

These are the rationale and trade-offs recorded during the port. See the
[Stage 2 plan](ROADMAP.md#stage-2--engine--performance) for later decisions.

| Decision | Why |
| --- | --- |
| One atlas + instancing | up to 6 draw calls regardless of scene complexity (one per instance buffer — `sprite.rs::PASS_BUFFERS`; S1-G-3's blend runs split a range only where the C# re-begins the batch with another BlendState — up to 8 with the Lightsbane batches live); no per-tile state changes |
| Nearest filtering, no mips | Pixel-art identity; avoids shimmer from mip selection at integer zoom |
| Screen-pixel snapping for entities | Player/NPC sprites are drawn at interpolated sub-pixel world positions; nearest sampling then changes the source texel phase every frame (visible as a face row appearing/disappearing). Rounding the sprite's top-left to an integer screen pixel keeps the texel grid fixed while the camera still moves smoothly |
| Vanilla HUD textures and layout | The hotbar, hearts, breath and boss bar use the original `Inventory_Back`, `Heart`, `Bubble` and `UI_BossBar` sheets with the constants from `GUIHotbarDrawInner`, `ClassicPlayerResourcesDisplaySet` and `BigProgressBarHelper`, instead of custom panels |
| Half-texel UV inset in the vertex shader | At fractional camera/zoom alignments a sprite edge can land exactly on a pixel centre; nearest sampling at `uv = 1.0` then picks the transparent 2 px gap between 18 px frames, which showed as a 1 px grid of holes. Insisting on texel centres keeps every sample inside the source rect |
| CPU-side culling | Visible set is ~1–2 k tiles; a compute cull would cost more than it saves at this scale |
| Row-major tiles | [`World::index`](../crates/tr-core/src/world.rs) puts adjacent x coordinates in contiguous slots. A vertical scan advances by the world width. |
| Generated tile tables | `TileID.Sets.*` and the merge relation are extracted from the decompiled source by `tools/GenTileData`, so framing stays in sync with the game instead of drifting from hand-copied lists |
| 9-sliced solid blocks | Matches `DrawSingleTile_SlicedBlock`: outer 4 px bands average the block's light with its neighbour, which is what makes "Color"/"White" light look smooth instead of tiled |
| Two liquid draw passes | `Main.DrawLiquid(bg: true)` paints opaque water before walls and tiles (the parallax never shows through), then the foreground pass at `DEFAULT_OPACITY` tints entities, walls and the lakebed. Skipping the background pass is what made the lake look dark and transparent |
| Liquid behind shoreline slopes | `DrawTile_LiquidBehindTile` draws `LiquidSlope_*` masks behind blocks standing in liquid, so the transparent corner of a shore slope shows water. The original skips it when water is both above and beside the slope; we fill that case because it is exactly the visible vanilla shoreline gap |
| Liquid light via a 3×3 split | `Lighting.GetCornerColors` interpolates four corner averages on the GPU; the instanced pipeline carries one tint, so the visible rect is split into 3×3 sub-quads whose flat tints sample the same bilinear field, keeping tile-scale light banding out of the water |
| Screen-space sky, sun/moon, stars and parallax layers | Their layout follows `DrawSunAndMoon`/`DrawSurfaceBG` (parallax and screen sizes, not tile units), so zooming the camera does not stretch the sky. The helper converts the screen rectangle back into camera-relative world coordinates for the shared sprite batch |
| Axis-separated player AABB | Small (20×42) and slow (≤10 px/tick); sub-tile axis resolution plus a one-tile step is enough and keeps slope/tile interactions debuggable. Slopes currently collide as full cells |
| Local re-frame after edits | A mined/placed block can only change the frames of a 2-tile neighbourhood; re-framing 5×5 cells keeps editing at interactive speed instead of re-framing 5M tiles |
| Local column sunlight | The original seeds only `y <= worldSurface`; hills above the average would be dark and valleys below it black. Seeding per column keeps every surface slope lit without opening up caves |
| Native generator + save | The game's own generator is ~45 k lines; a compact deterministic model gives a real world to iterate on, and `.trwld` round-trips every tile field |
| Tree sprites outside the tile batch | Canopies are 80×80 and branches 40×40, anchored to transparent tiles; drawing them after the tile pass matches `DrawTrees` and keeps normal tiles on the fast path |
| Manual debug UI | Avoids pinning egui to wgpu 30 (version coupling), keeps binary small |
| Light and world range cached | A static view costs 0 ms of light/tile work (D2 + G6); panning still gets ~50 % light-cache hits, and `TR_NOCACHE` keeps the uncached path measurable |
| `TR_*` env instrumentation | Deterministic screenshots/benchmarks without desktop automation |
| One trait per C# interface, not per class | `FrontScreenBehaviours` and `LightEngine` exist because the C# has an interface there; elsewhere the refactor splits by file/module shape so the graph stays queryable without inventing abstractions the original does not have |

## Where the next systems plug in

Historical extension notes, not the current backlog. Check the
[task catalog](ROADMAP.md#task-catalog) before starting work.

- **Chunking / meshing** — replace the per-frame tile loop (`render/tiles.rs`) with cached
  chunk instance buffers keyed by (chunk, light revision), only rebuilt on change.
- **Biome skylines** — forest, desert, ocean and snow use the vanilla layer sets with
  vertical parallax and the original's `bgAlphaFrontLayer`/`bgAlphaFarBackLayer`
  cross-fade (`render/sky.rs` + `biome.rs`). The corruption/crimson/jungle/hallow/mushroom
  sets plug into the same `SkyAssets`/`draw_bg_layer`/`advance_bg_alphas` path once those
  biomes (and their `SceneMetrics` zones) exist; storms, lightning and snowfall are the
  remaining weather pieces (`rain.rs`).
- **Liquid surface smoothing** — the flow simulation is a direct port of `Liquid.Update`
  (`tr-core/src/liquid.rs`) and the renderer (`render/liquids.rs`) uses the original's
  `VisibleLiquidLevel`/edge-wall draw cache, so shorelines and partly filled cells taper
  like the original. The remaining pieces are the shimmer-specific `DrawShimmer`
  distortion and the honey/shimmer `Draw()` passes, which currently share the normal
  liquid path.
- **Tile entities / furniture** — `TileObjectData` port producing multi-tile sprites in
  `render/tiles.rs`.
- **More lighting modes** — add a `LightMode` variant and a `LightStyle`
  (`tr-core/src/lighting/params.rs`); the tile pass and shader are driven by the style, so
  no new draw path is needed.
- **Entities** — `world_sim/` owns the fixed-step order; new systems join as a module plus
  one `FixedStepper` tick in the original call order. Player draw layers, items, health
  and inventory are the next M2/M3 work.
